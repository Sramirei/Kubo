//! Server administration: accounts, database privileges, processes and variables.
use super::{bounded, db_error, writable_database, State, BUSY};
use mysql_async::{prelude::Queryable, Conn, Row};
use serde::{Deserialize, Serialize};

const SYSTEM_USERS: [&str; 5] = [
    "mariadb.sys",
    "mysql.sys",
    "mysql.session",
    "mysql.infoschema",
    "debian-sys-maint",
];

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Account {
    pub user: String,
    pub host: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UserInfo {
    pub user: String,
    pub host: String,
    pub current: bool,
    pub protected: bool,
}

#[derive(Copy, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Privilege {
    Select,
    Insert,
    Update,
    Delete,
    Create,
    Alter,
    Drop,
    Index,
    References,
    CreateView,
    ShowView,
    Trigger,
    Execute,
    CreateRoutine,
    AlterRoutine,
    Event,
    CreateTemporaryTables,
    LockTables,
}

impl Privilege {
    fn sql(self) -> &'static str {
        match self {
            Self::Select => "SELECT",
            Self::Insert => "INSERT",
            Self::Update => "UPDATE",
            Self::Delete => "DELETE",
            Self::Create => "CREATE",
            Self::Alter => "ALTER",
            Self::Drop => "DROP",
            Self::Index => "INDEX",
            Self::References => "REFERENCES",
            Self::CreateView => "CREATE VIEW",
            Self::ShowView => "SHOW VIEW",
            Self::Trigger => "TRIGGER",
            Self::Execute => "EXECUTE",
            Self::CreateRoutine => "CREATE ROUTINE",
            Self::AlterRoutine => "ALTER ROUTINE",
            Self::Event => "EVENT",
            Self::CreateTemporaryTables => "CREATE TEMPORARY TABLES",
            Self::LockTables => "LOCK TABLES",
        }
    }
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum UserAction {
    Create {
        password: String,
    },
    SetPassword {
        password: String,
    },
    Drop,
    Grant {
        database: String,
        privileges: Vec<Privilege>,
    },
    Revoke {
        database: String,
    },
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UserInput {
    pub connection_id: String,
    pub account: Account,
    pub action: UserAction,
    pub confirmation: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Process {
    pub id: String,
    pub user: String,
    pub host: String,
    pub database: Option<String>,
    pub command: String,
    pub seconds: String,
    pub state: Option<String>,
    pub query: Option<String>,
    pub own: bool,
}

#[derive(Serialize)]
pub struct Server {
    pub processes: Vec<Process>,
    pub variables: Vec<(String, String)>,
    pub status: Vec<(String, String)>,
}

/// String literal for the sessions opened by `Session::visual`, where backslash escapes apply.
fn literal(value: &str) -> String {
    format!("'{}'", value.replace('\\', "\\\\").replace('\'', "\\'"))
}

fn account(value: &Account) -> Result<String, String> {
    let user_ok = !value.user.is_empty()
        && value.user.chars().count() <= 80
        && !value.user.chars().any(char::is_control);
    let host_ok = !value.host.is_empty()
        && value.host.len() <= 255
        && value
            .host
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b".%_:-/".contains(&byte));
    if !user_ok || !host_ok {
        return Err("Revisa el usuario (1 a 80 caracteres) y el equipo de origen.".into());
    }
    Ok(format!("{}@{}", literal(&value.user), literal(&value.host)))
}

fn password(value: &str) -> Result<String, String> {
    if value.is_empty() || value.len() > 256 || value.chars().any(char::is_control) {
        return Err("La contraseña debe tener de 1 a 256 caracteres sin saltos de línea.".into());
    }
    Ok(literal(value))
}

/// In `GRANT … ON db.*` the database name is a pattern: `_` and `%` must be escaped.
fn grant_target(database: &str) -> Result<String, String> {
    writable_database(database)?;
    Ok(format!(
        "`{}`.*",
        database
            .replace('\\', "\\\\")
            .replace('_', "\\_")
            .replace('%', "\\%")
            .replace('`', "``")
    ))
}

pub(super) fn statement(account_value: &Account, action: &UserAction) -> Result<String, String> {
    let who = account(account_value)?;
    Ok(match action {
        UserAction::Create { password: value } => {
            format!("CREATE USER {who} IDENTIFIED BY {}", password(value)?)
        }
        UserAction::SetPassword { password: value } => {
            format!("ALTER USER {who} IDENTIFIED BY {}", password(value)?)
        }
        UserAction::Drop => format!("DROP USER {who}"),
        UserAction::Grant {
            database,
            privileges,
        } => {
            if privileges.is_empty() {
                return Err("Elige al menos un privilegio.".into());
            }
            let mut names: Vec<&str> = privileges.iter().map(|item| item.sql()).collect();
            names.dedup();
            format!(
                "GRANT {} ON {} TO {who}",
                names.join(", "),
                grant_target(database)?
            )
        }
        UserAction::Revoke { database } => format!(
            "REVOKE ALL PRIVILEGES ON {} FROM {who}",
            grant_target(database)?
        ),
    })
}

/// Server versions append password hashes to `SHOW GRANTS`; they never reach the interface.
pub(super) fn redact(grant: &str) -> String {
    let upper = grant.to_ascii_uppercase();
    match upper.find(" IDENTIFIED ") {
        Some(start) => {
            let grant_option = if upper[start..].ends_with(" WITH GRANT OPTION") {
                " WITH GRANT OPTION"
            } else {
                ""
            };
            format!("{}{grant_option}", &grant[..start])
        }
        None => grant.to_owned(),
    }
}

async fn current_account(conn: &mut Conn) -> Result<String, String> {
    conn.query_first::<String, _>("SELECT CURRENT_USER()")
        .await
        .map_err(db_error)?
        .ok_or_else(|| "El servidor no informó la cuenta actual.".into())
}

fn protected(user: &str) -> bool {
    SYSTEM_USERS.contains(&user)
}

impl State {
    pub async fn users(&self, id: &str) -> Result<Vec<UserInfo>, String> {
        let session = self.session(id).await?;
        bounded(async {
            let mut conn = session.visual().await?;
            let current = current_account(&mut conn).await?;
            let rows: Vec<(String, String)> = conn
                .query("SELECT User, Host FROM mysql.user WHERE Host <> '' ORDER BY User, Host LIMIT 1000")
                .await
                .map_err(db_error)?;
            Ok(rows
                .into_iter()
                .map(|(user, host)| UserInfo {
                    current: current == format!("{user}@{host}"),
                    protected: protected(&user),
                    user,
                    host,
                })
                .collect())
        })
        .await
    }

    pub async fn grants(&self, id: &str, value: Account) -> Result<Vec<String>, String> {
        let who = account(&value)?;
        let session = self.session(id).await?;
        bounded(async {
            let mut conn = session.visual().await?;
            let rows: Vec<String> = conn
                .query(format!("SHOW GRANTS FOR {who}"))
                .await
                .map_err(db_error)?;
            Ok(rows.iter().map(|grant| redact(grant)).collect())
        })
        .await
    }

    pub async fn user_operation(&self, input: UserInput) -> Result<(), String> {
        let sql = statement(&input.account, &input.action)?;
        let name = format!("{}@{}", input.account.user, input.account.host);
        if input.confirmation != name {
            return Err(format!("Escribe {name} para confirmar."));
        }
        if protected(&input.account.user) {
            return Err("Las cuentas internas del servidor están protegidas.".into());
        }
        let session = self.session(&input.connection_id).await?;
        let _work = session.work.try_lock().map_err(|_| BUSY.to_owned())?;
        bounded(async {
            let mut conn = session.visual().await?;
            if !matches!(input.action, UserAction::Create { .. })
                && current_account(&mut conn).await? == name
            {
                return Err(
                    "Kubo no modifica la cuenta de esta conexión para no dejarte sin acceso. Usa otra cuenta o el editor SQL."
                        .into(),
                );
            }
            conn.query_drop(sql).await.map_err(db_error)
        })
        .await
    }

    pub async fn server(&self, id: &str) -> Result<Server, String> {
        let session = self.session(id).await?;
        bounded(async {
            let mut conn = session.visual().await?;
            let own = u64::from(conn.id());
            let rows: Vec<Row> = conn
                .query("SELECT ID, USER, HOST, DB, COMMAND, TIME, STATE, LEFT(INFO, 500) FROM information_schema.PROCESSLIST ORDER BY TIME DESC LIMIT 500")
                .await
                .map_err(db_error)?;
            let processes = rows
                .into_iter()
                .map(|row| {
                    let text = |index| {
                        row.get_opt::<Option<String>, _>(index)
                            .and_then(Result::ok)
                            .flatten()
                    };
                    let pid = text(0).unwrap_or_default();
                    Process {
                        own: pid == own.to_string(),
                        id: pid,
                        user: text(1).unwrap_or_default(),
                        host: text(2).unwrap_or_default(),
                        database: text(3),
                        command: text(4).unwrap_or_default(),
                        seconds: text(5).unwrap_or_default(),
                        state: text(6),
                        query: text(7),
                    }
                })
                .collect();
            let variables = conn
                .query("SHOW GLOBAL VARIABLES")
                .await
                .map_err(db_error)?;
            let status = conn.query("SHOW GLOBAL STATUS").await.map_err(db_error)?;
            Ok(Server {
                processes,
                variables,
                status,
            })
        })
        .await
    }

    pub async fn kill(&self, id: &str, process: &str, confirmation: &str) -> Result<(), String> {
        let number: u64 = process
            .parse()
            .map_err(|_| "El identificador del proceso no es válido.".to_owned())?;
        if confirmation != process {
            return Err(format!("Escribe {process} para confirmar."));
        }
        let session = self.session(id).await?;
        bounded(async {
            let mut conn = session.visual().await?;
            if number == u64::from(conn.id()) {
                return Err("Ese proceso pertenece a esta consulta.".into());
            }
            conn.query_drop(format!("KILL CONNECTION {number}"))
                .await
                .map_err(db_error)
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn who(user: &str, host: &str) -> Account {
        Account {
            user: user.into(),
            host: host.into(),
        }
    }

    #[test]
    fn account_statements_quote_values_and_database_patterns() {
        let sql = statement(
            &who("o'neil\\", "localhost"),
            &UserAction::Create {
                password: "a'; DROP USER x; --".into(),
            },
        )
        .unwrap();
        assert_eq!(
            sql,
            "CREATE USER 'o\\'neil\\\\'@'localhost' IDENTIFIED BY 'a\\'; DROP USER x; --'"
        );
        let grant = statement(
            &who("app", "%"),
            &UserAction::Grant {
                database: "my_app`x".into(),
                privileges: vec![Privilege::Select, Privilege::ShowView],
            },
        )
        .unwrap();
        assert_eq!(
            grant,
            "GRANT SELECT, SHOW VIEW ON `my\\_app``x`.* TO 'app'@'%'"
        );
        assert!(statement(&who("a", "x' OR 1"), &UserAction::Drop).is_err());
        assert!(statement(
            &who("a", "%"),
            &UserAction::Revoke {
                database: "mysql".into()
            }
        )
        .is_err());
        assert!(statement(
            &who("a", "%"),
            &UserAction::Create {
                password: String::new()
            }
        )
        .is_err());
    }

    #[test]
    fn grants_never_expose_password_hashes() {
        assert_eq!(
            redact("GRANT USAGE ON *.* TO `a`@`%` IDENTIFIED BY PASSWORD '*ABC' WITH GRANT OPTION"),
            "GRANT USAGE ON *.* TO `a`@`%` WITH GRANT OPTION"
        );
        assert_eq!(
            redact("GRANT USAGE ON *.* TO `a`@`%` IDENTIFIED VIA ed25519 USING 'k'"),
            "GRANT USAGE ON *.* TO `a`@`%`"
        );
    }
}
