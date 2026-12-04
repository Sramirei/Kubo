use super::*;
use futures_util::TryStreamExt;
use std::time::Instant;
use tokio_postgres::{error::ErrorPosition, SimpleQueryMessage};

// SQL editor diagnostics only: never include DETAIL/HINT/internal queries, which
// can contain row contents. Connection and visual-operation errors stay sanitized.
fn sql_error(error: tokio_postgres::Error, session: &Session) -> String {
    let Some(db) = error.as_db_error() else {
        return db_error(error);
    };
    // Only structural diagnostics are safe to echo. PostgreSQL can include SQL
    // literals in quoted excerpts; custom RAISE messages can contain arbitrary data.
    let mut message = String::new();
    if matches!(
        db.code().code(),
        "42601" | "42703" | "42P01" | "42883" | "22012" | "25P02" | "57014"
    ) {
        let mut quoted = false;
        for character in db.message().chars() {
            if character == '"' {
                quoted = !quoted;
                if quoted {
                    message.push_str("[contenido omitido]");
                }
            } else if !quoted {
                message.push(character);
            }
        }
    }
    if let Some(password) = session.config.get_password().filter(|p| !p.is_empty()) {
        if let Ok(password) = std::str::from_utf8(password) {
            message = message.replace(password, "[credencial omitida]");
        }
    }
    let position = match db.position() {
        Some(ErrorPosition::Original(position)) => format!(" Posición: {position}."),
        _ => String::new(),
    };
    format!(
        "{} {}{}",
        db_error(error),
        message.chars().take(1024).collect::<String>(),
        position
    )
}

pub(super) async fn execute(session: &Session, input: QueryInput) -> Result<QueryOutcome, String> {
    if input.sql.trim().is_empty()
        || input.sql.len() > 262144
        || !(1..=600).contains(&input.timeout_seconds)
    {
        return Err("Introduce SQL (máximo 256 KiB) y un tiempo de 1 a 600 segundos.".into());
    }
    let started = Instant::now();
    let timeout = (input.timeout_seconds * 1000).to_string();
    // A previous failed transaction must be recoverable with ROLLBACK from the editor.
    let _ = session
        .sql
        .execute(
            "SELECT set_config('statement_timeout',$1,false)",
            &[&timeout],
        )
        .await;
    let mut results = Vec::new();
    let mut current = QueryResult::default();
    let mut row_count = 0;
    let mut bytes = 0;
    let mut limited = false;
    let operation = async {
        let stream = session
            .sql
            .simple_query_raw(&input.sql)
            .await
            .map_err(|error| sql_error(error, session))?;
        futures_util::pin_mut!(stream);
        while let Some(message) = stream
            .try_next()
            .await
            .map_err(|error| sql_error(error, session))?
        {
            match message {
                SimpleQueryMessage::RowDescription(columns) => {
                    if !current.columns.is_empty() {
                        results.push(std::mem::take(&mut current));
                    }
                    current.columns = columns.iter().map(|c| c.name().to_owned()).collect();
                }
                SimpleQueryMessage::Row(row) => {
                    let values = (0..row.len())
                        .map(|i| row.get(i).map(str::to_owned))
                        .collect::<Vec<_>>();
                    let size = values
                        .iter()
                        .map(|v| v.as_ref().map_or(4, String::len) + 16)
                        .sum::<usize>();
                    if row_count >= 500 || bytes + size > 1_048_576 {
                        limited = true;
                        break;
                    }
                    bytes += size;
                    row_count += 1;
                    current.rows.push(values);
                }
                SimpleQueryMessage::CommandComplete(affected) => {
                    current.affected_rows = Some(affected);
                    results.push(std::mem::take(&mut current));
                    if results.len() >= 100 {
                        limited = true;
                        break;
                    }
                }
                _ => {}
            }
        }
        Ok::<(), String>(())
    };
    let result =
        tokio::time::timeout(Duration::from_secs(input.timeout_seconds as u64), operation).await;
    if !current.columns.is_empty() {
        results.push(current);
    }
    let timed_out = result.is_err();
    let mut error = match result {
        Ok(Ok(())) => None,
        Ok(Err(e)) => Some(e),
        Err(_) => Some("La consulta alcanzó su tiempo máximo. Se solicitó su cancelación.".into()),
    };
    let mut session_closed = false;
    if limited || timed_out {
        let cancel = tokio::time::timeout(
            Duration::from_secs(2),
            session.sql.cancel_token().cancel_query(NoTls),
        )
        .await;
        // ReadyForQuery is observed by a subsequent request; discard if PostgreSQL does not respond.
        let ready =
            tokio::time::timeout(Duration::from_secs(3), session.sql.simple_query("SELECT 1"))
                .await;
        let ready_confirmed = match &ready {
            Ok(Ok(_)) => true,
            Ok(Err(error)) => error
                .as_db_error()
                .is_some_and(|db| db.code().code() == "25P02"),
            _ => false,
        };
        if !matches!(cancel, Ok(Ok(()))) || !ready_confirmed {
            session_closed = true;
            error=Some("Se cerró la sesión tras interrumpir la consulta. No se pudo confirmar la detención del trabajo en el servidor; revisa su estado antes de reconectar.".into());
        }
    }
    let state = tokio::time::timeout(
        Duration::from_secs(3),
        session.client.query_opt(
            "SELECT state FROM pg_stat_activity WHERE pid=$1",
            &[&session.sql_pid],
        ),
    )
    .await;
    let transaction_open =
        matches!(state,Ok(Ok(Some(ref row))) if row.get::<_,String>(0).contains("transaction"));
    // CommandComplete reports execution, not durability. PostgreSQL may roll
    // back an implicit multi-statement transaction after an error; explicit COMMITs
    // may also have succeeded. Do not claim either zero writes or committed counts.
    if error.is_some() || limited {
        for result in &mut results {
            result.affected_rows = None;
        }
    }
    let warning = if limited {
        Some("Se alcanzó el límite de resultados (500 filas, 1 MiB o 100 sentencias). La ejecución se interrumpió; las escrituras ya confirmadas no se deshacen. Acota la consulta para continuar.".into())
    } else if error.is_some() {
        Some("Conteos no confirmados: el script falló y puede haber revertido escrituras. Los COMMIT explícitos anteriores pueden conservar cambios. Revisa los datos antes de repetirlo.".into())
    } else {
        None
    };
    Ok(QueryOutcome {
        results,
        error,
        warning,
        elapsed_ms: started.elapsed().as_millis(),
        transaction_open,
        session_closed,
    })
}
