use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};

use rusqlite::{
    fallible_iterator::FallibleIterator,
    hooks::{AuthAction, AuthContext, Authorization},
    Batch, Connection,
};
use serde::{Deserialize, Serialize};

use super::{
    lock, sqlite_error,
    values::{row_bytes, row_cells, Cell, MAX_RESULT_BYTES},
    ActiveQuery, Result, Session,
};

const MAX_SQL_BYTES: usize = 256 * 1024;
const MAX_STATEMENTS: usize = 40;
const MAX_ROWS: usize = 200;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueryInput {
    pub(super) id: String,
    operation_id: String,
    sql: String,
    timeout_seconds: u64,
    schema_only: bool,
    confirmation: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QueryOutcome {
    statements: Vec<QueryResult>,
    elapsed_ms: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct QueryResult {
    columns: Vec<String>,
    rows: Vec<Vec<Cell>>,
    affected_rows: Option<u64>,
    truncated: bool,
}

#[derive(Default)]
struct Policy {
    user_sql: AtomicBool,
    saw_ddl: AtomicBool,
    schema_only: bool,
}

pub(super) fn bounded<T>(
    connection: &mut Connection,
    duration: Duration,
    execute: impl FnOnce(&mut Connection) -> Result<T>,
) -> Result<T> {
    bounded_until(connection, duration, || false, execute)
}

pub(super) fn bounded_until<T>(
    connection: &mut Connection,
    duration: Duration,
    cancelled: impl Fn() -> bool + Send + 'static,
    execute: impl FnOnce(&mut Connection) -> Result<T>,
) -> Result<T> {
    let started = Instant::now();
    connection
        .progress_handler(
            800,
            Some(move || cancelled() || started.elapsed() >= duration),
        )
        .map_err(sqlite_error)?;
    let result = execute(connection);
    connection
        .progress_handler(0, None::<fn() -> bool>)
        .map_err(sqlite_error)?;
    result.map_err(|error| {
        if error == "SQLite interrumpió la operación." && started.elapsed() >= duration {
            "Se agotó el tiempo de esta operación SQLite.".into()
        } else {
            error
        }
    })
}

pub(super) fn execute(
    session: &Session,
    connection: &mut Connection,
    input: QueryInput,
) -> Result<QueryOutcome> {
    if input.sql.trim().is_empty() || input.sql.len() > MAX_SQL_BYTES || input.sql.contains('\0') {
        return Err("Introduce SQL válido de hasta 256 KiB.".into());
    }
    if !(1..=120).contains(&input.timeout_seconds)
        || input.operation_id.is_empty()
        || input.operation_id.len() > 100
    {
        return Err("Configura un tiempo de 1 a 120 segundos y una operación válida.".into());
    }
    if input.confirmation != session.info.path {
        return Err("Confirma el archivo SQLite de destino antes de ejecutar el SQL.".into());
    }
    if input.schema_only {
        session.require_write()?;
    }

    let started = Instant::now();
    let duration = Duration::from_secs(input.timeout_seconds);
    let cancel = Arc::new(AtomicBool::new(false));
    let policy = Arc::new(Policy {
        schema_only: input.schema_only,
        ..Policy::default()
    });
    let auth_policy = policy.clone();
    connection
        .authorizer(Some(move |context: AuthContext<'_>| {
            authorize(&auth_policy, context)
        }))
        .map_err(sqlite_error)?;
    let query_policy = policy.clone();
    let query_cancel = cancel.clone();
    let install = connection.progress_handler(
        800,
        Some(move || {
            query_policy.user_sql.load(Ordering::Acquire)
                && (query_cancel.load(Ordering::Acquire) || started.elapsed() >= duration)
        }),
    );
    if let Err(error) = install {
        connection
            .authorizer(None::<fn(AuthContext<'_>) -> Authorization>)
            .map_err(sqlite_error)?;
        return Err(sqlite_error(error));
    }

    *lock(&session.active)? = Some(ActiveQuery {
        id: input.operation_id,
        cancel: cancel.clone(),
    });
    let result = run(connection, session, &policy, &input.sql, || {
        if cancel.load(Ordering::Acquire) {
            Err("Consulta cancelada. Los cambios del script se revirtieron.".into())
        } else if started.elapsed() >= duration {
            Err("Se agotó el tiempo de la consulta. Los cambios del script se revirtieron.".into())
        } else {
            Ok(())
        }
    });
    *lock(&session.active)? = None;
    connection
        .progress_handler(0, None::<fn() -> bool>)
        .map_err(sqlite_error)?;
    connection
        .authorizer(None::<fn(AuthContext<'_>) -> Authorization>)
        .map_err(sqlite_error)?;
    result.map(|statements| QueryOutcome {
        statements,
        elapsed_ms: started.elapsed().as_millis() as u64,
    })
}

fn run(
    connection: &Connection,
    session: &Session,
    policy: &Policy,
    sql: &str,
    check: impl Fn() -> Result<()>,
) -> Result<Vec<QueryResult>> {
    let transaction = connection.unchecked_transaction().map_err(sqlite_error)?;
    policy.user_sql.store(true, Ordering::Release);
    let result = run_statements(&transaction, policy, sql, &check);
    policy.user_sql.store(false, Ordering::Release);
    let mut active = lock(&session.active)?;
    // A cancel accepted before this lock prevents commit; any later cancel sees a completed operation.
    *active = None;
    check()?;
    let statements = result?;
    transaction.commit().map_err(sqlite_error)?;
    Ok(statements)
}

fn run_statements(
    connection: &Connection,
    policy: &Policy,
    sql: &str,
    check: &impl Fn() -> Result<()>,
) -> Result<Vec<QueryResult>> {
    let mut batch = Batch::new(connection, sql);
    let mut outcomes = Vec::new();
    let mut remaining_bytes = MAX_RESULT_BYTES;
    loop {
        check()?;
        policy.saw_ddl.store(false, Ordering::Release);
        let number = outcomes.len() + 1;
        let error_for = |error| format!("Sentencia {number}: {}", sqlite_error(error));
        let Some(mut statement) = batch.next().map_err(error_for)? else {
            break;
        };
        if outcomes.len() == MAX_STATEMENTS {
            return Err("Ejecuta hasta 40 sentencias por script.".into());
        }
        if policy.schema_only && !outcomes.is_empty() {
            return Err("Aplica un cambio de estructura visual por operación.".into());
        }
        if policy.schema_only && !policy.saw_ddl.load(Ordering::Acquire) {
            return Err(format!(
                "La sentencia {number} no es un cambio de estructura SQLite."
            ));
        }
        if statement.parameter_count() > 0 {
            return Err(format!(
                "La sentencia {number} contiene parámetros sin valor."
            ));
        }
        let before = connection.total_changes();
        let columns: Vec<String> = statement.column_names().map(str::to_owned).collect();
        let header_bytes = serde_json::to_vec(&columns)
            .map_err(|_| "No se pudieron representar las columnas del resultado.")?
            .len();
        remaining_bytes = remaining_bytes
            .checked_sub(header_bytes)
            .ok_or("Los encabezados superan el tamaño admitido para los resultados de SQL.")?;
        let read_only = statement.readonly();
        let mut cursor = statement.query([]).map_err(error_for)?;
        let mut rows = Vec::new();
        let mut truncated = false;
        while let Some(row) = cursor.next().map_err(error_for)? {
            check()?;
            if rows.len() < MAX_ROWS && !truncated {
                if let Ok(cells) = row_cells(row, columns.len()) {
                    let bytes = row_bytes(&cells)?;
                    if bytes <= remaining_bytes {
                        remaining_bytes -= bytes;
                        rows.push(cells);
                        continue;
                    }
                }
            }
            truncated = true;
            if read_only {
                break;
            }
        }
        let affected_rows = (!read_only).then(|| connection.total_changes().saturating_sub(before));
        outcomes.push(QueryResult {
            columns,
            rows,
            affected_rows,
            truncated,
        });
    }
    if outcomes.is_empty() {
        return Err("El script no contiene sentencias ejecutables.".into());
    }
    Ok(outcomes)
}

fn authorize(policy: &Policy, context: AuthContext<'_>) -> Authorization {
    if !policy.user_sql.load(Ordering::Acquire) {
        return Authorization::Allow;
    }
    use AuthAction::*;
    match context.action {
        CreateTempIndex { .. }
        | CreateTempTable { .. }
        | CreateTempTrigger { .. }
        | CreateTempView { .. }
        | DropTempIndex { .. }
        | DropTempTable { .. }
        | DropTempTrigger { .. }
        | DropTempView { .. }
            if policy.schema_only && !policy.saw_ddl.load(Ordering::Acquire) =>
        {
            Authorization::Deny
        }
        AlterTable { database_name, .. } if policy.schema_only && database_name != "main" => {
            Authorization::Deny
        }
        Attach { .. } | Detach { .. } | Transaction { .. } | Savepoint { .. } | Unknown { .. } => {
            Authorization::Deny
        }
        Pragma {
            pragma_name,
            pragma_value,
        } => {
            let name = pragma_name.to_ascii_lowercase();
            let readable = matches!(
                name.as_str(),
                "table_list"
                    | "table_info"
                    | "table_xinfo"
                    | "index_list"
                    | "index_info"
                    | "index_xinfo"
                    | "foreign_key_list"
                    | "foreign_key_check"
                    | "quick_check"
                    | "integrity_check"
            ) || pragma_value.is_none()
                && matches!(
                    name.as_str(),
                    "foreign_keys"
                        | "journal_mode"
                        | "page_count"
                        | "page_size"
                        | "schema_version"
                        | "user_version"
                        | "freelist_count"
                        | "encoding"
                        | "compile_options"
                );
            if readable {
                Authorization::Allow
            } else {
                Authorization::Deny
            }
        }
        Function { function_name }
            if ["load_extension", "writefile", "readfile", "fts3_tokenizer"]
                .iter()
                .any(|blocked| function_name.eq_ignore_ascii_case(blocked)) =>
        {
            Authorization::Deny
        }
        CreateVtable { module_name, .. } | DropVtable { module_name, .. }
            if !matches!(
                module_name.to_ascii_lowercase().as_str(),
                "fts3" | "fts4" | "fts5" | "rtree" | "rtree_i32"
            ) =>
        {
            Authorization::Deny
        }
        CreateIndex { .. }
        | CreateTable { .. }
        | CreateTrigger { .. }
        | CreateView { .. }
        | CreateVtable { .. }
        | DropIndex { .. }
        | DropTable { .. }
        | DropTrigger { .. }
        | DropView { .. }
        | DropVtable { .. }
        | AlterTable { .. } => {
            policy.saw_ddl.store(true, Ordering::Release);
            Authorization::Allow
        }
        _ => Authorization::Allow,
    }
}
