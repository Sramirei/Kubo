use super::*;

impl DatabaseState {
    pub async fn server_catalog(&self, id: &str) -> Result<ServerCatalog, String> {
        let session = self.session(id).await?;
        let _guard = session
            .browse_gate
            .try_lock()
            .map_err(|_| "Espera a que termine la operación actual.".to_owned())?;
        let rows = session.client.query("SELECT datname,pg_get_userbyid(datdba),has_database_privilege(oid,'CONNECT') FROM pg_database WHERE NOT datistemplate AND datallowconn ORDER BY datname LIMIT 2001", &[]).await.map_err(db_error)?;
        if rows.len() > 2000 {
            return Err(
                "Hay más de 2000 bases de datos; usa SQL para explorar este servidor.".into(),
            );
        }
        let databases = rows
            .into_iter()
            .map(|r| DatabaseInfo {
                name: r.get(0),
                owner: r.get(1),
                connectable: r.get(2),
            })
            .collect();
        let rows = session.client.query("SELECT nspname FROM pg_namespace WHERE nspname NOT IN ('pg_catalog','information_schema') AND left(nspname,3)<>'pg_' AND has_schema_privilege(oid,'USAGE') ORDER BY nspname LIMIT 2001", &[]).await.map_err(db_error)?;
        if rows.len() > 2000 {
            return Err("Hay más de 2000 esquemas; usa SQL para explorar esta base.".into());
        }
        Ok(ServerCatalog {
            databases,
            schemas: rows.into_iter().map(|r| r.get(0)).collect(),
        })
    }
    pub async fn switch_database(
        &self,
        id: &str,
        database: &str,
    ) -> Result<ConnectionInfo, String> {
        let session = self.session(id).await?;
        self.connect(ConnectionInput {
            name: session.info.name.clone(),
            host: session.info.host.clone(),
            port: session.info.port,
            database: database.into(),
            user: session.info.user.clone(),
            password: String::from_utf8(session.config.get_password().unwrap_or_default().to_vec())
                .map_err(|_| "Credenciales no disponibles".to_owned())?,
        })
        .await
    }
    pub async fn database_operation(
        &self,
        input: DatabaseOperationInput,
    ) -> Result<DatabaseOperationResult, String> {
        let session = self.session(&input.connection_id).await?;
        if matches!(
            input.database.as_str(),
            "postgres" | "template0" | "template1"
        ) {
            return Err("Kubo protege postgres, template0 y template1. Usa SQL de administración para estas bases del sistema.".into());
        }
        let valid = |name: &str| !name.is_empty() && name.len() <= 63 && !name.contains('\0');
        if !valid(&input.database) {
            return Err("Nombre de base de datos inválido (máximo 63 bytes).".into());
        }
        let statement = match input.operation {
            DatabaseOperation::Rename => {
                let new_name = input
                    .new_name
                    .as_deref()
                    .filter(|name| valid(name))
                    .ok_or("Revisa el nombre nuevo (máximo 63 bytes).")?;
                if matches!(new_name, "postgres" | "template0" | "template1") {
                    return Err("El nombre está reservado para una base del sistema.".into());
                }
                format!(
                    "ALTER DATABASE {} RENAME TO {}",
                    quote_ident(&input.database),
                    quote_ident(new_name)
                )
            }
            DatabaseOperation::Drop => format!("DROP DATABASE {}", quote_ident(&input.database)),
        };
        // Serialize with connects; never terminate somebody else's PostgreSQL session.
        let _connecting = self.connecting.lock().await;
        let mut config = session.config.clone();
        config.dbname("postgres");
        let (maintenance, driver) =
            tokio::time::timeout(Duration::from_secs(8), config.connect(NoTls))
                .await
                .map_err(|_| "La conexión de administración tardó demasiado.".to_owned())?
                .map_err(db_error)?;
        let task = tokio::spawn(async move {
            let _ = driver.await;
        });
        let result=async {
            // Check existence, ownership and destination before closing any Kubo session.
            let record=maintenance.query_opt("SELECT pg_has_role(datdba,'USAGE') OR (SELECT rolsuper FROM pg_roles WHERE rolname=current_user) FROM pg_database WHERE datname=$1", &[&input.database]).await.map_err(db_error)?;
            if !record.ok_or("La base de datos ya no existe.")?.get::<_,bool>(0) {return Err("Solo el propietario o un superusuario puede administrar esta base.".into());}
            if let Some(name)=input.new_name.as_ref().filter(|_|matches!(input.operation,DatabaseOperation::Rename)) {
                if maintenance.query_one("SELECT EXISTS(SELECT 1 FROM pg_database WHERE datname=$1)",&[name]).await.map_err(db_error)?.get::<_,bool>(0) {return Err("Ya existe una base de datos con ese nombre.".into());}
            }
            let targets=self.sessions.lock().await.values().filter(|s|s.info.host==session.info.host&&s.info.port==session.info.port&&s.info.database==input.database).cloned().collect::<Vec<_>>();
            let mut guards=Vec::new();
            for target in &targets {
                guards.push(target.browse_gate.try_lock().map_err(|_|"Hay una operación de tabla activa en esta base.".to_owned())?);
                guards.push(target.sql_gate.try_lock().map_err(|_|"Hay una consulta activa en esta base.".to_owned())?);
            }
            // These gates are already held: calling disconnect would wait on ourselves.
            // Mark every target before removing any, so a concurrent close cannot leave
            // a partially closed set on this validation path.
            let mut marked: Vec<&Session> = Vec::new();
            for target in &targets {
                if target.closing.compare_exchange(false,true,Ordering::AcqRel,Ordering::Acquire).is_err() {
                    for previous in marked {previous.closing.store(false,Ordering::Release);}
                    return Err("Una conexión se está cerrando. Espera y vuelve a intentar.".into());
                }
                marked.push(target);
            }
            let mut closed_session_ids=Vec::new();
            for target in &targets {self.finish_disconnect(target).await;closed_session_ids.push(target.info.id.clone());}
            // DROP/RENAME cannot execute inside a transaction. No FORCE, no CASCADE.
            let error=maintenance.batch_execute(&statement).await.err().map(db_error);
            Ok(DatabaseOperationResult {closed_session_ids,error})
        }.await;
        task.abort();
        result
    }
}
