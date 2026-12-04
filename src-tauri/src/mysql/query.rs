use super::{
    data::{row_cells, Cell, MAX_PAGE_BYTES},
    db_error, identifier, open, ActiveQuery, State,
};
use futures_util::StreamExt;
use mysql_async::{prelude::Queryable, Conn, OptsBuilder, Row};
use serde::{Deserialize, Serialize};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::sync::{watch, Notify};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct QueryInput {
    connection_id: String,
    database: Option<String>,
    operation_id: String,
    sql: String,
    timeout_seconds: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QueryOutcome {
    pub status: &'static str,
    pub results: Vec<QueryResult>,
    pub elapsed_ms: u64,
    pub truncated: bool,
    pub error: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QueryResult {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<Cell>>,
    pub affected_rows: String,
    pub truncated: bool,
}

impl State {
    pub async fn execute(&self, input: QueryInput) -> Result<QueryOutcome, String> {
        if input.sql.trim().is_empty() || input.sql.len() > 1024 * 1024 || input.sql.contains('\0')
        {
            return Err("Introduce una consulta de hasta 1 MiB sin caracteres nulos.".into());
        }
        if input.operation_id.is_empty()
            || input.operation_id.len() > 100
            || !input
                .operation_id
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
            || !(1..=120).contains(&input.timeout_seconds)
        {
            return Err(
                "Revisa el identificador y el tiempo máximo de consulta (1 a 120 segundos).".into(),
            );
        }
        let session = self.session(&input.connection_id).await?;
        let mut gate = session.queries.lock().await;
        session.ensure_open()?;
        if gate.active.is_some() {
            return Err("Ya hay una consulta ejecutándose en esta conexión.".into());
        }
        if !gate.used_id.insert(input.operation_id.clone()) {
            return Err("Ese identificador de consulta ya se usó en esta conexión.".into());
        }
        let cancel = Arc::new(Notify::new());
        let (finish, completed) = watch::channel(None);
        gate.active = Some(ActiveQuery {
            id: input.operation_id.clone(),
            cancel: cancel.clone(),
            completed,
        });
        drop(gate);

        let opts = session.opts.clone();
        let session = session.clone();
        let task = tokio::spawn(async move {
            let outcome = run(input, opts, cancel).await;
            let confirmed = outcome
                .as_ref()
                .is_ok_and(|value| value.status != "unconfirmed")
                || outcome.is_err();
            let mut query = session.queries.lock().await;
            let _ = finish.send(Some(confirmed));
            query.active.take();
            outcome
        });
        task.await
            .map_err(|_| "Se interrumpió el ejecutor SQL.".to_owned())?
    }

    pub async fn cancel(&self, id: &str, operation_id: &str) -> Result<(), String> {
        let session = self.session(id).await?;
        let queries = session.queries.lock().await;
        if let Some(active) = queries
            .active
            .as_ref()
            .filter(|query| query.id == operation_id)
        {
            active.cancel.notify_one();
        }
        Ok(())
    }
}

async fn run(
    input: QueryInput,
    opts: mysql_async::Opts,
    signal: Arc<Notify>,
) -> Result<QueryOutcome, String> {
    let started = Instant::now();
    let opts: mysql_async::Opts = match input.database.as_deref() {
        Some(database) => {
            identifier(database)?;
            OptsBuilder::from_opts(opts).db_name(Some(database)).into()
        }
        None => opts,
    };
    let control_opts = OptsBuilder::from_opts(opts.clone())
        .db_name(None::<String>)
        .into();
    let setup = async { tokio::try_join!(open(opts), open(control_opts)) };
    let (mut connection, mut control) = tokio::select! {
        result = setup => result?,
        _ = signal.notified() => return Ok(interrupted(started, "cancelled", true)),
    };
    let connection_id = connection.id();
    let outcome = tokio::select! {
        biased;
        _ = signal.notified() => "cancelled",
        _ = tokio::time::sleep(Duration::from_secs(input.timeout_seconds)) => "timeout",
        output = collect(&mut connection, input.sql, started) => return Ok(output),
    };
    let terminated = tokio::time::timeout(
        Duration::from_secs(5),
        terminate(&mut control, connection_id),
    )
    .await
    .is_ok_and(|result| result);
    Ok(interrupted(started, outcome, terminated))
}

pub(super) async fn terminate(control: &mut Conn, connection_id: u32) -> bool {
    match control
        .query_drop(format!("KILL CONNECTION {connection_id}"))
        .await
    {
        Ok(()) => {}
        Err(mysql_async::Error::Server(error)) if error.code == 1094 => return true,
        Err(_) => return false,
    }
    loop {
        let exists = control
            .exec_first::<u64, _, _>(
                "SELECT COUNT(*) FROM information_schema.PROCESSLIST WHERE ID = ?",
                (connection_id,),
            )
            .await;
        match exists {
            Ok(Some(0)) => return true,
            Ok(Some(_)) => tokio::time::sleep(Duration::from_millis(50)).await,
            _ => return false,
        }
    }
}

fn interrupted(started: Instant, reason: &'static str, terminated: bool) -> QueryOutcome {
    let message = match (reason, terminated) {
        ("timeout", true) => "Se agotó el tiempo y el servidor cerró la sesión de esta consulta.",
        (_, true) => "La ejecución fue cancelada.",
        ("timeout", false) => {
            "Se agotó el tiempo y no se pudo confirmar que el servidor detuviera la consulta."
        }
        (_, false) => "No se pudo confirmar que el servidor detuviera la consulta.",
    };
    QueryOutcome {
        status: if terminated { reason } else { "unconfirmed" },
        elapsed_ms: started.elapsed().as_millis() as u64,
        error: Some(format!(
            "{message} Las escrituras ya confirmadas pueden permanecer."
        )),
        results: Vec::new(),
        truncated: false,
    }
}

async fn collect(conn: &mut Conn, sql: String, started: Instant) -> QueryOutcome {
    let mut outcome = QueryOutcome {
        status: "completed",
        results: Vec::new(),
        elapsed_ms: 0,
        truncated: false,
        error: None,
    };
    if let Err(error) = drain(conn, sql, &mut outcome).await {
        outcome.status = "failed";
        outcome.error = Some(db_error(error));
    }
    outcome.elapsed_ms = started.elapsed().as_millis() as u64;
    outcome
}

async fn drain(
    conn: &mut Conn,
    sql: String,
    outcome: &mut QueryOutcome,
) -> mysql_async::Result<()> {
    let mut result = conn.query_iter(sql).await?;
    let mut bytes = 0;
    let mut total_rows = 0;
    while let Some(mut stream) = result.stream::<Row>().await? {
        if outcome.results.len() == 30 {
            outcome.truncated = true;
            while let Some(row) = stream.next().await {
                row?;
            }
            continue;
        }
        let mut set = QueryResult {
            columns: stream
                .columns_ref()
                .iter()
                .map(|column| column.name_str().into_owned())
                .collect(),
            rows: Vec::new(),
            affected_rows: stream.affected_rows().to_string(),
            truncated: false,
        };
        let mut error = None;
        while let Some(row) = stream.next().await {
            let row = match row {
                Ok(row) => row,
                Err(failed) => {
                    error = Some(failed);
                    break;
                }
            };
            if total_rows >= 1000 || set.truncated {
                set.truncated = true;
                continue;
            }
            let row = row_cells(&row, true);
            let row_size = row.iter().map(Cell::size).sum::<usize>();
            if bytes + row_size > MAX_PAGE_BYTES {
                set.truncated = true;
                continue;
            }
            bytes += row_size;
            total_rows += 1;
            set.rows.push(row);
        }
        outcome.truncated |= set.truncated;
        outcome.results.push(set);
        if let Some(error) = error {
            return Err(error);
        }
    }
    Ok(())
}
