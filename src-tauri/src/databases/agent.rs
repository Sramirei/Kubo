//! Deliberately narrow metadata API for authorized MCP targets; no row/default SQL.
use super::*;
use serde_json::{json, Value};
impl DatabaseState {
    pub async fn agent_connections(&self) -> Vec<ConnectionInfo> {
        self.sessions
            .lock()
            .await
            .values()
            .filter(|s| !s.closing.load(Ordering::Acquire))
            .map(|s| s.info.clone())
            .collect()
    }
    pub async fn agent_connection(&self, id: &str) -> Result<ConnectionInfo, String> {
        Ok(self.session(id).await?.info.clone())
    }
    pub async fn agent_identity(&self, id: &str, table: &TableRef) -> Result<u32, String> {
        let session = self.session(id).await?;
        let table = table.clone();
        // The task owns the gate until PostgreSQL has actually drained the read.
        // Cancelling an MCP waiter only drops its JoinHandle, not this worker.
        tokio::spawn(async move {
            let _gate = session
                .browse_gate
                .try_lock()
                .map_err(|_| "Espera a que termine la operación actual.".to_owned())?;
            Ok::<_, String>(postgres::relation(&session.client, &table).await?.0)
        })
        .await
        .map_err(|_| "La lectura de metadatos no pudo completarse.".to_owned())?
    }
    #[cfg_attr(windows, allow(dead_code))] // Called only by the pending Windows MCP transport.
    pub async fn agent_schema(
        &self,
        id: &str,
        table: &TableRef,
        expected: u32,
        allowed: &[(u32, String)],
    ) -> Result<Value, String> {
        let session = self.session(id).await?;
        let table = table.clone();
        let allowed = allowed.to_vec();
        tokio::spawn(async move {
        let _gate = session
            .browse_gate
            .try_lock()
            .map_err(|_| "Espera a que termine la operación actual.".to_owned())?;
        let (oid, _) = postgres::relation(&session.client, &table).await?;
        if oid != expected {
            return Err("El recurso cambió. Vuelve a seleccionarlo en Kubo.".into());
        }
        let columns=session.client.query("SELECT a.attname,pg_catalog.format_type(a.atttypid,a.atttypmod),NOT a.attnotnull,EXISTS(SELECT 1 FROM pg_index i WHERE i.indrelid=a.attrelid AND i.indisprimary AND a.attnum=ANY(i.indkey)) FROM pg_attribute a WHERE a.attrelid=$1 AND a.attnum>0 AND NOT a.attisdropped ORDER BY a.attnum LIMIT 201",&[&oid]).await.map_err(db_error)?;
        if columns.len() > 200 {
            return Err("Selecciona una tabla con hasta 200 columnas.".into());
        }
        // Index expressions/predicates/definitions may contain literals: only names
        // of physical key columns are projected, expressions are represented as null.
        let indexes=session.client.query("SELECT ci.relname,i.indisunique,ARRAY(SELECT a.attname::text FROM unnest(i.indkey) WITH ORDINALITY k(attnum,n) LEFT JOIN pg_attribute a ON a.attrelid=i.indrelid AND a.attnum=k.attnum ORDER BY k.n) FROM pg_index i JOIN pg_class ci ON ci.oid=i.indexrelid WHERE i.indrelid=$1 ORDER BY ci.relname LIMIT 201",&[&oid]).await.map_err(db_error)?;
        if indexes.len() > 200 {
            return Err("Selecciona una tabla con hasta 200 índices.".into());
        }
        let relations=session.client.query("SELECT conname,confrelid,ARRAY(SELECT a.attname::text FROM unnest(conkey) WITH ORDINALITY k(attnum,n) JOIN pg_attribute a ON a.attrelid=conrelid AND a.attnum=k.attnum ORDER BY k.n) FROM pg_constraint WHERE conrelid=$1 AND contype='f' ORDER BY conname LIMIT 201",&[&oid]).await.map_err(db_error)?;
        if relations.len() > 200 {
            return Err("Selecciona una tabla con hasta 200 relaciones.".into());
        }
        let relations=relations.into_iter().filter_map(|r|{let target:u32=r.get(1);let target=allowed.iter().find(|(oid,_)|*oid==target)?;Some(json!({"name":r.get::<_,String>(0),"columns":r.get::<_,Vec<String>>(2),"targetResourceId":target.1}))}).collect::<Vec<_>>();
        let result = json!({"schema":table.schema,"table":table.name,"relations":relations,"columns":columns.into_iter().map(|r|json!({"name":r.get::<_,String>(0),"dataType":r.get::<_,String>(1),"nullable":r.get::<_,bool>(2),"primaryKey":r.get::<_,bool>(3)})).collect::<Vec<_>>(),"indexes":indexes.into_iter().map(|r|json!({"name":r.get::<_,String>(0),"unique":r.get::<_,bool>(1),"columns":r.get::<_,Vec<Option<String>>>(2)})).collect::<Vec<_>>()});
        if postgres::relation(&session.client, &table).await?.0 != expected {
            return Err("El recurso cambió. Vuelve a seleccionarlo en Kubo.".into());
        }
        Ok::<_,String>(result)
        }).await.map_err(|_|"La lectura de metadatos no pudo completarse.".to_owned())?
    }
}
