use std::{
    io::{BufReader, Read, Write},
    path::Path,
    sync::{
        atomic::{AtomicU8, Ordering},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};

use rusqlite::{
    backup::{Backup, StepResult},
    Connection, TransactionBehavior,
};
use serde::Serialize;

use super::{
    files::{open_connection, NewFile, SelectedFile},
    lock, query, schema, sqlite_error,
    values::{row_cells, Cell},
    Registry, Result,
};

const MAX_IMPORT_BYTES: u64 = 64 * 1024 * 1024;
const BACKUP_TIMEOUT: Duration = Duration::from_secs(300);
const ACTIVE: u8 = 0;
const CANCELLED: u8 = 1;
const FINALIZING: u8 = 2;
const CANCELLATION: &str = "Transferencia SQLite cancelada antes de confirmar los cambios.";

pub struct TransferJob {
    registry: Arc<Registry>,
    operation_id: String,
    signal: Arc<TransferControl>,
}

pub(super) struct TransferControl(AtomicU8);

impl TransferControl {
    pub(super) fn cancel(&self) -> Result<()> {
        match self
            .0
            .compare_exchange(ACTIVE, CANCELLED, Ordering::AcqRel, Ordering::Acquire)
        {
            Ok(_) | Err(CANCELLED) => Ok(()),
            Err(_) => Err("SQLite está confirmando el resultado de esta transferencia.".into()),
        }
    }

    fn cancelled(&self) -> bool {
        self.0.load(Ordering::Acquire) == CANCELLED
    }
}

impl TransferJob {
    pub(super) fn register(registry: &Arc<Registry>, operation_id: &str) -> Result<Self> {
        if operation_id.is_empty() || operation_id.len() > 100 {
            return Err("El identificador de la transferencia SQLite no es válido.".into());
        }
        let mut jobs = lock(&registry.transfers)?;
        if jobs.contains_key(operation_id) || jobs.len() >= 32 {
            return Err(
                "La transferencia ya existe o hay demasiadas transferencias activas.".into(),
            );
        }
        let signal = Arc::new(TransferControl(AtomicU8::new(ACTIVE)));
        jobs.insert(operation_id.to_owned(), signal.clone());
        Ok(Self {
            registry: registry.clone(),
            operation_id: operation_id.to_owned(),
            signal,
        })
    }

    pub fn check(&self) -> Result<()> {
        if self.signal.cancelled() {
            Err(CANCELLATION.into())
        } else {
            Ok(())
        }
    }

    pub(super) fn validate(&self, registry: &Arc<Registry>) -> Result<()> {
        if !Arc::ptr_eq(&self.registry, registry) {
            return Err("La transferencia pertenece a otra sesión de Kubo.".into());
        }
        self.check()
    }

    pub(super) fn timed<T>(
        &self,
        connection: &mut Connection,
        timeout: Duration,
        task: impl FnOnce(&mut Connection) -> Result<T>,
    ) -> Result<T> {
        self.check()?;
        let signal = self.signal.clone();
        query::bounded_until(connection, timeout, move || signal.cancelled(), task).map_err(
            |error| {
                if self.signal.cancelled() {
                    CANCELLATION.into()
                } else {
                    error
                }
            },
        )
    }

    fn finalize(&self) -> Result<()> {
        match self.signal.0.compare_exchange(
            ACTIVE,
            FINALIZING,
            Ordering::AcqRel,
            Ordering::Acquire,
        ) {
            Ok(_) => Ok(()),
            Err(CANCELLED) => Err(CANCELLATION.into()),
            Err(_) => Err("SQLite ya confirmó esta transferencia.".into()),
        }
    }
}

impl Drop for TransferJob {
    fn drop(&mut self) {
        if let Ok(mut jobs) = self.registry.transfers.lock() {
            jobs.remove(&self.operation_id);
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferInfo {
    path: String,
    rows: Option<u64>,
    bytes: u64,
}

pub(super) fn export_csv(
    connection: &Connection,
    name: &str,
    path: &Path,
    job: &TransferJob,
) -> Result<TransferInfo> {
    let destination = NewFile::new(path)?;
    let mut staging = destination.stage()?;
    let transaction = connection.unchecked_transaction().map_err(sqlite_error)?;
    let object = schema::object(&transaction, name)?;
    let columns: Vec<_> = schema::columns(&transaction, &object)?
        .into_iter()
        .filter(|column| {
            if object.kind == schema::ObjectKind::Table {
                column.hidden == 0
            } else {
                column.hidden != 1
            }
        })
        .collect();
    let sql = format!(
        "SELECT {} FROM {}",
        schema::select_columns(&columns),
        schema::qualified(name)
    );
    let mut statement = transaction.prepare(&sql).map_err(sqlite_error)?;
    let mut cursor = statement.query([]).map_err(sqlite_error)?;
    let mut rows = 0u64;
    {
        let mut writer = csv::Writer::from_writer(staging.as_file_mut());
        writer
            .write_record(columns.iter().map(|column| &column.name))
            .map_err(csv_error)?;
        while let Some(row) = cursor.next().map_err(sqlite_error)? {
            job.check()?;
            let fields = row_cells(row, columns.len())?
                .iter()
                .map(|cell| {
                    serde_json::to_string(cell)
                        .map_err(|_| "No se pudo representar un valor SQLite en CSV.")
                })
                .collect::<std::result::Result<Vec<_>, _>>()?;
            writer.write_record(fields).map_err(csv_error)?;
            rows += 1;
        }
        writer.flush().map_err(|_| "No se pudo guardar el CSV.")?;
    }
    let bytes = destination.publish(staging, || job.finalize())?;
    Ok(info(&destination, Some(rows), bytes))
}

pub(super) fn import_csv(
    connection: &mut Connection,
    source: &SelectedFile,
    name: &str,
    typed: bool,
    job: &TransferJob,
) -> Result<TransferInfo> {
    let file = source.open_read()?;
    let bytes = file
        .metadata()
        .map_err(|_| "No se pudo inspeccionar el archivo CSV.")?
        .len();
    if bytes == 0 || bytes > MAX_IMPORT_BYTES {
        return Err("Selecciona un CSV de entre 1 byte y 64 MiB.".into());
    }
    let mut reader = csv::Reader::from_reader(BufReader::new(file).take(MAX_IMPORT_BYTES + 1));
    let headers = reader.headers().map_err(csv_error)?.clone();
    if headers.is_empty()
        || headers
            .iter()
            .collect::<std::collections::HashSet<_>>()
            .len()
            != headers.len()
    {
        return Err("El CSV requiere encabezados de columna únicos.".into());
    }
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(sqlite_error)?;
    let object = schema::object(&transaction, name)?;
    if object.kind != schema::ObjectKind::Table {
        return Err("El CSV solo se puede importar en una tabla SQLite ordinaria.".into());
    }
    let columns = schema::columns(&transaction, &object)?;
    for name in &headers {
        schema::check_editable(&columns, name)?;
    }
    let mut rows = 0u64;
    for result in reader.records() {
        job.check()?;
        let row = result.map_err(csv_error)?;
        let fields: Vec<_> = row
            .iter()
            .map(|value| {
                if typed {
                    serde_json::from_str::<Cell>(value).map_err(|_| {
                        format!(
                            "Fila {}: un campo no usa el formato CSV tipado de Kubo.",
                            rows + 1
                        )
                    })
                } else {
                    Ok(Cell::Text(value.into()))
                }
            })
            .collect::<Result<_>>()?;
        let inserted = schema::insert(&transaction, &object, &columns, headers.iter().zip(&fields))
            .map_err(|error| format!("Fila {}: {error}", rows + 1))?;
        if inserted != 1 {
            return Err(format!(
                "Fila {}: SQLite no insertó exactamente una fila.",
                rows + 1
            ));
        }
        rows += 1;
    }
    let consumed = reader.position().byte();
    if consumed != bytes || consumed > MAX_IMPORT_BYTES {
        return Err(
            "El tamaño del CSV cambió durante la lectura. Se revirtió la importación.".into(),
        );
    }
    source.validate_file()?;
    job.finalize()?;
    transaction.commit().map_err(sqlite_error)?;
    Ok(TransferInfo {
        path: source.path().to_string_lossy().into_owned(),
        rows: Some(rows),
        bytes,
    })
}

pub(super) fn backup(
    connection: &Connection,
    path: &Path,
    job: &TransferJob,
) -> Result<TransferInfo> {
    let destination = NewFile::new(path)?;
    let mut staging = destination.stage()?;
    {
        let mut target = open_connection(staging.path(), false)?;
        let started = Instant::now();
        {
            let backup = Backup::new(connection, &mut target).map_err(sqlite_error)?;
            loop {
                job.check()?;
                if started.elapsed() >= BACKUP_TIMEOUT {
                    return Err(
                        "Se agotó el tiempo de la copia SQLite. El archivo final no se publicó."
                            .into(),
                    );
                }
                match backup.step(128).map_err(sqlite_error)? {
                    StepResult::Done => break,
                    StepResult::Busy | StepResult::Locked => {
                        thread::sleep(Duration::from_millis(40))
                    }
                    _ => thread::yield_now(),
                }
            }
        }
        let journal: String = target
            .query_row("PRAGMA main.journal_mode = DELETE", [], |row| row.get(0))
            .map_err(sqlite_error)?;
        if journal != "delete" {
            return Err("No se pudo preparar una copia SQLite independiente.".into());
        }
        let remaining = BACKUP_TIMEOUT
            .checked_sub(started.elapsed())
            .ok_or("Se agotó el tiempo de la copia SQLite. El archivo final no se publicó.")?;
        let integrity: String = job.timed(&mut target, remaining, |connection| {
            connection
                .query_row("PRAGMA main.quick_check(1)", [], |row| row.get(0))
                .map_err(sqlite_error)
        })?;
        if integrity != "ok" {
            return Err("La verificación de integridad de la copia SQLite falló.".into());
        }
        target.close().map_err(|(_, error)| sqlite_error(error))?;
    }
    staging
        .as_file_mut()
        .flush()
        .map_err(|_| "No se pudo guardar la copia SQLite.")?;
    let bytes = destination.publish(staging, || job.finalize())?;
    Ok(info(&destination, None, bytes))
}

fn info(destination: &NewFile, rows: Option<u64>, bytes: u64) -> TransferInfo {
    TransferInfo {
        path: destination.path().to_string_lossy().into_owned(),
        rows,
        bytes,
    }
}

fn csv_error(error: csv::Error) -> String {
    if let Some(position) = error.position() {
        format!(
            "CSV no válido cerca de la línea {}. Revisa el formato y la codificación UTF-8.",
            position.line()
        )
    } else {
        "No se pudo leer o escribir el archivo CSV.".into()
    }
}
