use super::*;
use futures_util::TryStreamExt;
use serde::{Deserialize, Serialize};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoleInfo {
    pub name: String,
    pub login: bool,
    pub superuser: bool,
    pub inherit: bool,
    pub create_db: bool,
    pub create_role: bool,
    pub memberships: Vec<String>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgrammableObject {
    pub kind: String,
    pub schema: String,
    pub name: String,
    pub identity: String,
    pub definition: String,
}
#[derive(Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum AdminAction {
    CreateRole {
        name: String,
    },
    DropRole {
        name: String,
    },
    RenameRole {
        name: String,
        new_name: String,
    },
    SetRoleLogin {
        name: String,
        login: bool,
    },
    GrantMembership {
        name: String,
        member: String,
    },
    RevokeMembership {
        name: String,
        member: String,
    },
    GrantTable {
        name: String,
        table: TableRef,
        privilege: TablePrivilege,
    },
    RevokeTable {
        name: String,
        table: TableRef,
        privilege: TablePrivilege,
    },
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TablePrivilege {
    Select,
    Insert,
    Update,
    Delete,
    Truncate,
    References,
    Trigger,
}
impl TablePrivilege {
    fn sql(&self) -> &'static str {
        match self {
            Self::Select => "SELECT",
            Self::Insert => "INSERT",
            Self::Update => "UPDATE",
            Self::Delete => "DELETE",
            Self::Truncate => "TRUNCATE",
            Self::References => "REFERENCES",
            Self::Trigger => "TRIGGER",
        }
    }
}
fn name(value: &str) -> Result<(), String> {
    if value.trim().is_empty() || value.len() > 63 || value.contains('\0') {
        return Err("Nombre inválido: usa de 1 a 63 bytes UTF-8 sin NUL.".into());
    }
    Ok(())
}
fn role(value: &str) -> Result<(), String> {
    name(value)?;
    if value.starts_with("pg_") || value == "PUBLIC" {
        return Err("Los roles del sistema y PUBLIC se administran desde SQL.".into());
    }
    Ok(())
}
fn admin_statement(action: &AdminAction, confirmation: &str) -> Result<String, String> {
    let target = match action {
        AdminAction::CreateRole { name }
        | AdminAction::DropRole { name }
        | AdminAction::RenameRole { name, .. }
        | AdminAction::SetRoleLogin { name, .. }
        | AdminAction::GrantMembership { name, .. }
        | AdminAction::RevokeMembership { name, .. }
        | AdminAction::GrantTable { name, .. }
        | AdminAction::RevokeTable { name, .. } => name,
    };
    role(target)?;
    if confirmation != target {
        return Err("Escribe exactamente el rol de destino para confirmar.".into());
    }
    let target = quote_ident(target);
    Ok(match action {
        AdminAction::CreateRole{..}=>format!("CREATE ROLE {target} NOLOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOREPLICATION NOBYPASSRLS"),
        AdminAction::DropRole{..}=>format!("DROP ROLE {target}"),
        AdminAction::RenameRole{new_name,..}=>{role(new_name)?;format!("ALTER ROLE {target} RENAME TO {}",quote_ident(new_name))},
        AdminAction::SetRoleLogin{login,..}=>format!("ALTER ROLE {target} {}",if *login {"LOGIN"}else{"NOLOGIN"}),
        AdminAction::GrantMembership{member,..}|AdminAction::RevokeMembership{member,..}=>{role(member)?;format!("{} {target} {} {}",if matches!(action,AdminAction::GrantMembership{..}){"GRANT"}else{"REVOKE"},if matches!(action,AdminAction::GrantMembership{..}){"TO"}else{"FROM"},quote_ident(member))},
        AdminAction::GrantTable{table,privilege,..}|AdminAction::RevokeTable{table,privilege,..}=>{
            name(&table.schema)?;name(&table.name)?;
            if table.schema.starts_with("pg_") || table.schema=="information_schema" {return Err("Los objetos del sistema están protegidos.".into());}
            format!("{} {} ON TABLE {} {} {target}",if matches!(action,AdminAction::GrantTable{..}){"GRANT"}else{"REVOKE"},privilege.sql(),qualified(table),if matches!(action,AdminAction::GrantTable{..}){"TO"}else{"FROM"})
        }
    })
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RelationEdge {
    pub schema: String,
    pub table: String,
    pub name: String,
    pub target_schema: String,
    pub target_table: String,
    pub definition: String,
}
impl DatabaseState {
    pub async fn relation_graph(&self, id: &str) -> Result<Vec<RelationEdge>, String> {
        let session = self.session(id).await?;
        let _guard = session
            .browse_gate
            .try_lock()
            .map_err(|_| "Espera a que termine la operación actual.".to_owned())?;
        let rows=session.client.query("SELECT n.nspname,t.relname,c.conname,rn.nspname,rt.relname,pg_catalog.pg_get_constraintdef(c.oid,true) FROM pg_catalog.pg_constraint c JOIN pg_catalog.pg_class t ON t.oid=c.conrelid JOIN pg_catalog.pg_namespace n ON n.oid=t.relnamespace JOIN pg_catalog.pg_class rt ON rt.oid=c.confrelid JOIN pg_catalog.pg_namespace rn ON rn.oid=rt.relnamespace WHERE c.contype='f' AND n.nspname NOT IN ('pg_catalog','information_schema') AND left(n.nspname,3)<>'pg_' ORDER BY 1,2,3 LIMIT 2001",&[]).await.map_err(db_error)?;
        if rows.len() > 2000 {
            return Err("Hay más de 2000 relaciones. Acota el catálogo desde SQL.".into());
        }
        Ok(rows
            .into_iter()
            .map(|r| RelationEdge {
                schema: r.get(0),
                table: r.get(1),
                name: r.get(2),
                target_schema: r.get(3),
                target_table: r.get(4),
                definition: r.get(5),
            })
            .collect())
    }
    pub async fn roles(&self, id: &str) -> Result<Vec<RoleInfo>, String> {
        let session = self.session(id).await?;
        let _guard = session
            .browse_gate
            .try_lock()
            .map_err(|_| "Espera a que termine la operación actual.".to_owned())?;
        let rows=session.client.query("SELECT r.rolname,r.rolcanlogin,r.rolsuper,r.rolinherit,r.rolcreatedb,r.rolcreaterole,ARRAY(SELECT parent.rolname FROM pg_catalog.pg_auth_members m JOIN pg_catalog.pg_roles parent ON parent.oid=m.roleid WHERE m.member=r.oid ORDER BY parent.rolname) FROM pg_catalog.pg_roles r ORDER BY r.rolname LIMIT 2001",&[]).await.map_err(db_error)?;
        if rows.len() > 2000 {
            return Err("Hay más de 2000 roles. Usa SQL para acotar el catálogo.".into());
        }
        Ok(rows
            .into_iter()
            .map(|r| RoleInfo {
                name: r.get(0),
                login: r.get(1),
                superuser: r.get(2),
                inherit: r.get(3),
                create_db: r.get(4),
                create_role: r.get(5),
                memberships: r.get(6),
            })
            .collect())
    }
    pub async fn admin_operation(
        &self,
        id: &str,
        action: AdminAction,
        confirmation: &str,
    ) -> Result<(), String> {
        let sql = admin_statement(&action, confirmation)?;
        let session = self.session(id).await?;
        let _guard = session
            .browse_gate
            .try_lock()
            .map_err(|_| "Espera a que termine la operación actual.".to_owned())?;
        // Role commands are each a single atomic PostgreSQL statement; no implicit DROP OWNED/CASCADE.
        session.client.batch_execute(&sql).await.map_err(db_error)
    }
    pub async fn programmable_objects(&self, id: &str) -> Result<Vec<ProgrammableObject>, String> {
        let session = self.session(id).await?;
        let _guard = session
            .browse_gate
            .try_lock()
            .map_err(|_| "Espera a que termine la operación actual.".to_owned())?;
        let rows=session.client.query_raw("SELECT 'view',n.nspname,c.relname,quote_ident(n.nspname)||'.'||quote_ident(c.relname),'CREATE OR REPLACE VIEW '||quote_ident(n.nspname)||'.'||quote_ident(c.relname)||' AS '||left(pg_catalog.pg_get_viewdef(c.oid,true),65537) FROM pg_catalog.pg_class c JOIN pg_catalog.pg_namespace n ON n.oid=c.relnamespace WHERE c.relkind='v' AND n.nspname NOT IN ('pg_catalog','information_schema') AND left(n.nspname,3)<>'pg_' UNION ALL SELECT CASE WHEN p.prokind='p' THEN 'procedure' ELSE 'function' END,n.nspname,p.proname,quote_ident(n.nspname)||'.'||quote_ident(p.proname)||'('||pg_catalog.pg_get_function_identity_arguments(p.oid)||')',left(pg_catalog.pg_get_functiondef(p.oid),65537) FROM pg_catalog.pg_proc p JOIN pg_catalog.pg_namespace n ON n.oid=p.pronamespace WHERE p.prokind IN ('f','p') AND n.nspname NOT IN ('pg_catalog','information_schema') AND left(n.nspname,3)<>'pg_' UNION ALL SELECT 'trigger',n.nspname,t.tgname,quote_ident(n.nspname)||'.'||quote_ident(c.relname)||'.'||quote_ident(t.tgname),left(pg_catalog.pg_get_triggerdef(t.oid,true),65537) FROM pg_catalog.pg_trigger t JOIN pg_catalog.pg_class c ON c.oid=t.tgrelid JOIN pg_catalog.pg_namespace n ON n.oid=c.relnamespace WHERE NOT t.tgisinternal AND n.nspname NOT IN ('pg_catalog','information_schema') AND left(n.nspname,3)<>'pg_' ORDER BY 2,3 LIMIT 2001",std::iter::empty::<&str>()).await.map_err(db_error)?;
        tokio::pin!(rows);
        let mut objects = Vec::new();
        let mut bytes = 0usize;
        while let Some(r) = rows.try_next().await.map_err(db_error)? {
            let object = ProgrammableObject {
                kind: r.get(0),
                schema: r.get(1),
                name: r.get(2),
                identity: r.get(3),
                definition: r.get(4),
            };
            bytes += object.definition.len();
            if object.definition.len() > 65536 || bytes > 2 * 1024 * 1024 {
                return Err("Las definiciones superan 64 KiB por objeto o 2 MiB en total. Selecciona objetos concretos desde SQL.".into());
            }
            objects.push(object);
            if objects.len() > 2000 {
                return Err(
                    "Hay más de 2000 objetos programables. Acota el catálogo desde SQL.".into(),
                );
            }
        }
        Ok(objects)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn role_actions_quote_and_protect_system_roles() {
        assert!(admin_statement(
            &AdminAction::CreateRole {
                name: "pg_test".into()
            },
            "pg_test"
        )
        .is_err());
        assert!(admin_statement(
            &AdminAction::CreateRole {
                name: "reader".into()
            },
            "other"
        )
        .is_err());
        assert!(admin_statement(
            &AdminAction::CreateRole {
                name: "x\"; SELECT 1;--".into()
            },
            "x\"; SELECT 1;--"
        )
        .unwrap()
        .starts_with("CREATE ROLE \"x\"\"; SELECT 1;--\" NOLOGIN"));
    }
}
