use super::{
    data::{self, column_list, insert_sql, row_cells, Cell, TableRef},
    db_error, dump, identifier, programs,
    transfer_jobs::{Job, Phase, CANCELLED},
    writable_database, State, BUSY,
};
use mysql_async::{prelude::Queryable, Conn, Params, TxOpts};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs::{File, OpenOptions},
    io::{self, BufRead, BufReader, BufWriter, Write},
    path::Path,
    sync::Arc,
    time::Duration,
};
use tempfile::NamedTempFile;

const FORMAT: &str = "kubo-mysql-v2";
const TABLE_FORMAT: &str = "kubo-mysql-tables-v1";
const MAX_RECORD_BYTES: u64 = 64 * 1024 * 1024;

enum Transfer {
    Export(TableRef),
    Import(TableRef),
    Backup(String),
    Restore(String),
    ExportSql(String),
    ImportSql(String),
}

impl Transfer {
    async fn run(self, conn: &mut Conn, path: &Path, job: &Job) -> Result<u64, String> {
        match self {
            Self::Export(table) => export(conn, &table, path, job).await,
            Self::Import(table) => import(conn, &table, path, job).await,
            Self::Backup(database) => backup(conn, &database, path, job).await,
            Self::Restore(database) => restore(conn, &database, path, job).await,
            Self::ExportSql(database) => export_sql(conn, &database, path, job).await,
            Self::ImportSql(database) => {
                let mut input = BufReader::new(regular_input(path)?);
                dump::import(conn, &database, &mut input, job).await
            }
        }
    }
}

impl State {
    pub async fn export_csv(
        &self,
        id: &str,
        operation_id: &str,
        table: TableRef,
        path: &Path,
    ) -> Result<u64, String> {
        self.transfer(id, operation_id, path, Transfer::Export(table))
            .await
    }

    pub async fn import_csv(
        &self,
        id: &str,
        operation_id: &str,
        table: TableRef,
        path: &Path,
    ) -> Result<u64, String> {
        self.transfer(id, operation_id, path, Transfer::Import(table))
            .await
    }

    pub async fn backup(
        &self,
        id: &str,
        operation_id: &str,
        database: &str,
        path: &Path,
    ) -> Result<u64, String> {
        writable_database(database)?;
        self.transfer(id, operation_id, path, Transfer::Backup(database.into()))
            .await
    }

    pub async fn restore(
        &self,
        id: &str,
        operation_id: &str,
        database: &str,
        confirmation: &str,
        path: &Path,
    ) -> Result<u64, String> {
        writable_database(database)?;
        if database != confirmation {
            return Err(
                "Escribe el nombre de la nueva base de datos para confirmar la restauración."
                    .into(),
            );
        }
        self.transfer(id, operation_id, path, Transfer::Restore(database.into()))
            .await
    }

    pub async fn export_sql(
        &self,
        id: &str,
        operation_id: &str,
        database: &str,
        path: &Path,
    ) -> Result<u64, String> {
        writable_database(database)?;
        self.transfer(id, operation_id, path, Transfer::ExportSql(database.into()))
            .await
    }

    /// Runs every statement of a user-chosen file; the confirmation names the target.
    pub async fn import_sql(
        &self,
        id: &str,
        operation_id: &str,
        database: &str,
        confirmation: &str,
        path: &Path,
    ) -> Result<u64, String> {
        writable_database(database)?;
        if database != confirmation {
            return Err(
                "Escribe el nombre de la base de datos para confirmar la importación.".into(),
            );
        }
        self.transfer(id, operation_id, path, Transfer::ImportSql(database.into()))
            .await
    }

    async fn transfer(
        &self,
        id: &str,
        operation_id: &str,
        path: &Path,
        transfer: Transfer,
    ) -> Result<u64, String> {
        if !path.is_absolute() || path.file_name().is_none() {
            return Err("Selecciona un archivo local.".into());
        }
        let session = self.session(id).await?;
        let job = {
            let mut jobs = session.transfer_jobs();
            session.ensure_open()?;
            let job = match jobs.get(operation_id) {
                Some(job) => job,
                None => jobs.reserve(operation_id)?,
            };
            job.start()?;
            job
        };
        let path = path.to_owned();
        tokio::spawn(async move {
            let result = async {
                let _guard = session.work.try_lock().map_err(|_| BUSY.to_owned())?;
                let conn = tokio::select! {
                    biased;
                    _ = job.cancelled.notified() => return Err(CANCELLED.into()),
                    value = super::bounded(session.visual()) => value?,
                };
                let runtime = tokio::runtime::Handle::current();
                let current = job.clone();
                // File IO is blocking, including individual CSV records.
                tokio::task::spawn_blocking(move || {
                    runtime.block_on(run_transfer(conn, &path, current, transfer))
                })
                .await
                .map_err(|_| "Se interrumpió la transferencia de archivo.".to_owned())?
            }
            .await;
            let (phase, confirmed) = match result.as_ref().map_err(String::as_str) {
                Ok(_) => (Phase::Completed, true),
                Err(CANCELLED) => (Phase::Cancelled, true),
                Err(UNCONFIRMED) => (Phase::Failed, false),
                Err(_) => (Phase::Failed, true),
            };
            job.finish(phase, confirmed);
            result
        })
        .await
        .map_err(|_| "Se interrumpió la transferencia de archivo.".to_owned())?
    }
}

const UNCONFIRMED: &str = "No se pudo comprobar que el servidor detuviera la transferencia.";

async fn run_transfer(
    mut conn: Conn,
    path: &Path,
    job: Arc<Job>,
    transfer: Transfer,
) -> Result<u64, String> {
    let result = tokio::select! {
        biased;
        _ = job.cancelled.notified() => Err(CANCELLED.into()),
        result = transfer.run(&mut conn, path, &job) => result,
    };
    if result
        .as_ref()
        .err()
        .is_some_and(|error| error == CANCELLED)
        || job.checkpoint().is_err()
    {
        let connection = conn.id();
        let control = super::open(conn.opts().clone()).await;
        let confirmed = match control {
            Ok(mut control) => tokio::time::timeout(
                Duration::from_secs(5),
                super::query::terminate(&mut control, connection),
            )
            .await
            .unwrap_or(false),
            Err(_) => false,
        };
        return Err(if confirmed { CANCELLED } else { UNCONFIRMED }.to_owned());
    }
    result
}

pub(super) fn file_error(_: impl std::fmt::Display) -> String {
    "No se pudo leer o escribir el archivo seleccionado. Comprueba los permisos y el espacio."
        .into()
}

fn invalid_backup(_: impl std::fmt::Debug) -> String {
    "El respaldo está incompleto o su formato no es compatible.".into()
}

fn regular_input(path: &Path) -> Result<File, String> {
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    if !std::fs::symlink_metadata(path)
        .map_err(file_error)?
        .file_type()
        .is_file()
    {
        return Err("Selecciona un archivo regular.".into());
    }
    let file = options.open(path).map_err(file_error)?;
    if !file.metadata().map_err(file_error)?.is_file() {
        return Err("Selecciona un archivo regular.".into());
    }
    Ok(file)
}

fn new_output(path: &Path) -> Result<NamedTempFile, String> {
    match std::fs::symlink_metadata(path) {
        Ok(_) => return Err("Ya existe un archivo con ese nombre. Elige un destino nuevo.".into()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(file_error(error)),
    }
    NamedTempFile::new_in(path.parent().ok_or("La carpeta de destino no existe.")?)
        .map_err(file_error)
}

fn finish_file(output: NamedTempFile, path: &Path) -> Result<(), String> {
    output.as_file().sync_all().map_err(file_error)?;
    output.persist_noclobber(path).map_err(file_error)?;
    Ok(())
}

async fn export_sql(
    conn: &mut Conn,
    database: &str,
    path: &Path,
    job: &Job,
) -> Result<u64, String> {
    let mut file = new_output(path)?;
    let mut output = BufWriter::new(file.as_file_mut());
    let rows = dump::export(conn, database, &mut output, job).await?;
    output.flush().map_err(file_error)?;
    drop(output);
    finish_file(file, path)?;
    Ok(rows)
}

async fn export(conn: &mut Conn, table: &TableRef, path: &Path, job: &Job) -> Result<u64, String> {
    job.phase(Phase::Exporting)?;
    let structure = data::describe(conn, table).await?;
    let columns = structure
        .columns
        .iter()
        .filter(|column| !column.generated())
        .collect::<Vec<_>>();
    let mut file = new_output(path)?;
    let mut csv = csv::Writer::from_writer(file.as_file_mut());
    csv.write_record(columns.iter().map(|column| column.name.as_str()))
        .map_err(file_error)?;

    let sql = format!("SELECT {} FROM {}", column_list(columns)?, table.sql()?);
    let mut result = conn.exec_iter(sql, ()).await.map_err(db_error)?;
    let mut count = 0;
    while let Some(row) = result.next().await.map_err(db_error)? {
        job.checkpoint()?;
        csv.write_record(row_cells(&row, false).iter().map(Cell::csv))
            .map_err(file_error)?;
        count += 1;
        job.rows(count);
    }
    job.phase(Phase::Finalizing)?;
    csv.flush().map_err(file_error)?;
    drop(csv);
    finish_file(file, path)?;
    Ok(count)
}

async fn import(conn: &mut Conn, table: &TableRef, path: &Path, job: &Job) -> Result<u64, String> {
    writable_database(&table.database)?;
    job.phase(Phase::Importing)?;
    let file = regular_input(path)?;
    let mut csv = csv::Reader::from_reader(file);
    let header = csv
        .headers()
        .map_err(|_| "CSV inválido. Revisa la fila de encabezados.")?
        .clone();
    let qualified = table.sql()?;
    let mut transaction = conn
        .start_transaction(TxOpts::default())
        .await
        .map_err(db_error)?;
    transaction
        .query_drop(format!("SELECT 1 FROM {qualified} LIMIT 0"))
        .await
        .map_err(db_error)?;
    let structure = data::describe(&mut transaction, table).await?;
    if !structure.editable {
        return Err("La importación con reversión requiere una tabla InnoDB de usuario.".into());
    }
    let mut seen = std::collections::BTreeSet::new();
    let mut names = Vec::new();
    for name in &header {
        if !seen.insert(name)
            || !structure
                .columns
                .iter()
                .any(|column| column.name == name && !column.generated())
        {
            return Err(
                "Cada encabezado debe ser una columna escribible y aparecer una sola vez.".into(),
            );
        }
        names.push(identifier(name)?);
    }
    if names.is_empty() {
        return Err("El CSV debe incluir una fila con nombres de columnas.".into());
    }
    let statement = transaction
        .prep(insert_sql(&qualified, &names))
        .await
        .map_err(db_error)?;
    let mut count = 0;
    for row in csv.records() {
        job.checkpoint()?;
        let row = row.map_err(|_| {
            format!(
                "Registro CSV {} inválido. Se canceló la importación.",
                count + 1
            )
        })?;
        let values = row
            .iter()
            .map(Cell::from_csv)
            .collect::<Result<Vec<_>, _>>()?;
        transaction
            .exec_drop(&statement, Params::Positional(values))
            .await
            .map_err(|error| format!("Registro CSV {}. {}", count + 1, db_error(error)))?;
        count += 1;
        job.rows(count);
    }
    job.phase(Phase::Finalizing)?;
    transaction.commit().await.map_err(db_error)?;
    Ok(count)
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Archive {
    format: String,
    charset: String,
    collation: String,
    #[serde(default)]
    source_database: Option<String>,
    tables: Vec<ArchiveTable>,
    #[serde(default)]
    objects: Vec<programs::Object>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ArchiveTable {
    name: String,
    ddl: String,
    columns: Vec<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum Record {
    Row { table: usize, values: Vec<Cell> },
    End { rows: u64 },
}

fn write_json(output: &mut impl Write, value: &impl Serialize) -> Result<(), String> {
    let content = serde_json::to_vec(value).map_err(file_error)?;
    if content.len() as u64 + 1 > MAX_RECORD_BYTES {
        return Err("Un registro supera los 64 MiB del formato de respaldo.".into());
    }
    output
        .write_all(&content)
        .and_then(|_| output.write_all(b"\n"))
        .map_err(file_error)
}

fn read_json<T: serde::de::DeserializeOwned>(
    input: &mut impl BufRead,
) -> Result<Option<T>, String> {
    let mut content = Vec::new();
    let bytes = BufRead::read_until(
        &mut std::io::Read::take(input, MAX_RECORD_BYTES + 1),
        b'\n',
        &mut content,
    )
    .map_err(file_error)?;
    if bytes == 0 {
        return Ok(None);
    }
    if bytes as u64 > MAX_RECORD_BYTES || content.last() != Some(&b'\n') {
        return Err(invalid_backup(()));
    }
    Ok(Some(
        serde_json::from_slice(&content).map_err(invalid_backup)?,
    ))
}

async fn archive_mode(conn: &mut Conn) -> Result<(), String> {
    conn.query_drop("SET SESSION sql_mode = 'STRICT_ALL_TABLES,NO_ENGINE_SUBSTITUTION,NO_BACKSLASH_ESCAPES,NO_AUTO_VALUE_ON_ZERO', SESSION time_zone = '+00:00', SESSION sql_quote_show_create = 1")
        .await.map_err(db_error)
}

async fn backup(conn: &mut Conn, database: &str, path: &Path, job: &Job) -> Result<u64, String> {
    job.phase(Phase::BackingUp)?;
    let mut file = new_output(path)?;
    let mut output = BufWriter::new(file.as_file_mut());
    archive_mode(conn).await?;
    conn.query_drop(format!("USE {}", identifier(database)?))
        .await
        .map_err(db_error)?;
    conn.query_drop("SET SESSION TRANSACTION ISOLATION LEVEL REPEATABLE READ")
        .await
        .map_err(db_error)?;
    conn.query_drop("START TRANSACTION WITH CONSISTENT SNAPSHOT, READ ONLY")
        .await
        .map_err(db_error)?;
    let (charset, collation): (String, String) = conn.exec_first(
        "SELECT DEFAULT_CHARACTER_SET_NAME,DEFAULT_COLLATION_NAME FROM information_schema.SCHEMATA WHERE BINARY SCHEMA_NAME=BINARY ?", (database,)
    ).await.map_err(db_error)?.ok_or("La base de datos no está disponible.")?;
    let tables: Vec<(String, Option<String>, String)> = conn.exec(
        "SELECT TABLE_NAME,ENGINE,TABLE_TYPE FROM information_schema.TABLES WHERE BINARY TABLE_SCHEMA=BINARY ? AND TABLE_TYPE<>'VIEW' ORDER BY TABLE_NAME", (database,)
    ).await.map_err(db_error)?;

    let mut archive = Archive {
        format: FORMAT.into(),
        charset,
        collation,
        source_database: Some(database.into()),
        tables: Vec::new(),
        objects: Vec::new(),
    };
    for (name, engine, kind) in tables {
        job.checkpoint()?;
        if kind != "BASE TABLE" || engine.as_deref() != Some("InnoDB") {
            return Err("El respaldo de base requiere que todas las tablas sean InnoDB.".into());
        }
        let reference = TableRef {
            name: name.clone(),
            database: database.into(),
        };
        let quoted = identifier(&name)?;
        conn.query_drop(format!("SELECT 1 FROM {quoted} LIMIT 0"))
            .await
            .map_err(db_error)?;
        let (_, ddl): (String, String) = conn
            .query_first(format!("SHOW CREATE TABLE {quoted}"))
            .await
            .map_err(db_error)?
            .ok_or("No se pudo obtener la definición de una tabla.")?;
        let structure = data::describe(conn, &reference).await?;
        if structure.constraints.iter().any(|key| {
            key.referenced_database
                .as_deref()
                .is_some_and(|owner| owner != database)
        }) {
            return Err("El respaldo no admite claves foráneas a otras bases.".into());
        }
        let columns = structure
            .columns
            .into_iter()
            .filter(|column| !column.generated())
            .map(|column| column.name)
            .collect();
        archive.tables.push(ArchiveTable { name, ddl, columns });
    }
    archive.objects = programs::collect(conn, database).await?;
    validate_archive(&archive)?;
    write_json(&mut output, &archive)?;
    let mut count = 0;
    for (index, table) in archive.tables.iter().enumerate() {
        let names = table
            .columns
            .iter()
            .map(|name| identifier(name))
            .collect::<Result<Vec<_>, _>>()?;
        let sql = format!(
            "SELECT {} FROM {}",
            names.join(", "),
            identifier(&table.name)?
        );
        let mut rows = conn.exec_iter(sql, ()).await.map_err(db_error)?;
        while let Some(row) = rows.next().await.map_err(db_error)? {
            job.checkpoint()?;
            write_json(
                &mut output,
                &Record::Row {
                    table: index,
                    values: row_cells(&row, false),
                },
            )?;
            count += 1;
            job.rows(count);
        }
    }
    job.phase(Phase::Finalizing)?;
    conn.query_drop("COMMIT").await.map_err(db_error)?;
    write_json(&mut output, &Record::End { rows: count })?;
    output.flush().map_err(file_error)?;
    drop(output);
    finish_file(file, path)?;
    Ok(count)
}

fn option_name(name: &str) -> Result<&str, String> {
    if name.is_empty()
        || name.len() > 64
        || !name
            .bytes()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == b'_')
    {
        return Err("El respaldo contiene un juego de caracteres o cotejamiento inválido.".into());
    }
    Ok(name)
}

#[derive(PartialEq)]
enum Token {
    Word(String),
    Identifier(String),
    Literal,
    Symbol(u8),
}

fn next_token(sql: &mut &str) -> Option<Token> {
    *sql = sql.trim_start();
    let first = sql.as_bytes().first().copied()?;
    match first {
        b'\'' | b'`' => {
            let mut value = String::new();
            let mut tail = &sql[1..];
            loop {
                let end = tail.find(char::from(first))?;
                value.push_str(&tail[..end]);
                tail = &tail[end + 1..];
                if tail.as_bytes().first() != Some(&first) {
                    *sql = tail;
                    break;
                }
                value.push(char::from(first));
                tail = &tail[1..];
            }
            Some(if first == b'`' {
                Token::Identifier(value)
            } else {
                Token::Literal
            })
        }
        _ if first.is_ascii_alphanumeric() || first == b'_' => {
            let end = sql
                .find(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_')
                .unwrap_or(sql.len());
            let word = sql[..end].to_ascii_uppercase();
            *sql = &sql[end..];
            Some(Token::Word(word))
        }
        _ if b"(),.=+-*%<>!&|^~?".contains(&first) => {
            *sql = &sql[1..];
            Some(Token::Symbol(first))
        }
        _ => None,
    }
}

fn validate_table_ddl(
    table: &ArchiveTable,
    tables: &BTreeMap<&str, &ArchiveTable>,
) -> Result<(), String> {
    let error = || {
        "El respaldo requiere definiciones InnoDB en el formato de Kubo, sin opciones externas ni referencias a otras bases.".to_owned()
    };
    let prefix = format!("CREATE TABLE {} (", identifier(&table.name)?);
    let mut sql = table.ddl.strip_prefix(&prefix).ok_or_else(error)?;
    let mut depth = 1;
    while depth > 0 {
        match next_token(&mut sql).ok_or_else(error)? {
            Token::Symbol(b'(') => depth += 1,
            Token::Symbol(b')') => depth -= 1,
            Token::Word(word) if word == "REFERENCES" => {
                match next_token(&mut sql) {
                    Some(Token::Identifier(name)) if tables.contains_key(name.as_str()) => {}
                    _ => return Err(error()),
                }
                if next_token(&mut sql) != Some(Token::Symbol(b'(')) {
                    return Err(error());
                }
                depth += 1;
            }
            Token::Word(word)
                if [
                    "SELECT",
                    "TABLESPACE",
                    "DIRECTORY",
                    "CONNECTION",
                    "DEFINER",
                    "LOAD_FILE",
                    "SLEEP",
                    "BENCHMARK",
                    "GET_LOCK",
                    "RELEASE_LOCK",
                ]
                .contains(&word.as_str()) =>
            {
                return Err(error())
            }
            _ => {}
        }
    }
    let mut engine = false;
    while !sql.trim().is_empty() {
        let Some(Token::Word(mut option)) = next_token(&mut sql) else {
            return Err(error());
        };
        if option == "DEFAULT" {
            let Some(Token::Word(default)) = next_token(&mut sql) else {
                return Err(error());
            };
            option = default;
        }
        if next_token(&mut sql) != Some(Token::Symbol(b'=')) {
            return Err(error());
        }
        let value = next_token(&mut sql).ok_or_else(error)?;
        match (option.as_str(), value) {
            ("ENGINE", Token::Word(value)) if value == "INNODB" && !engine => engine = true,
            ("CHARSET" | "COLLATE" | "ROW_FORMAT", Token::Word(_)) => {}
            ("AUTO_INCREMENT" | "KEY_BLOCK_SIZE", Token::Word(value))
                if value.bytes().all(|byte| byte.is_ascii_digit()) => {}
            ("COMMENT", Token::Literal) => {}
            _ => return Err(error()),
        }
    }
    if !engine {
        return Err(error());
    }
    Ok(())
}

fn validate_archive(archive: &Archive) -> Result<(), String> {
    match (archive.format.as_str(), archive.source_database.as_deref()) {
        (FORMAT, Some(source)) => {
            writable_database(source)?;
            programs::validate(&archive.objects, source)?;
        }
        (TABLE_FORMAT, None) if archive.objects.is_empty() => {}
        _ => return Err("El archivo no es un respaldo MySQL / MariaDB de Kubo.".into()),
    }
    option_name(&archive.charset)?;
    option_name(&archive.collation)?;
    let tables = archive
        .tables
        .iter()
        .map(|table| (table.name.as_str(), table))
        .collect::<BTreeMap<_, _>>();
    if tables.len() != archive.tables.len() {
        return Err("El respaldo contiene tablas duplicadas.".into());
    }
    for table in &archive.tables {
        validate_table_ddl(table, &tables)?;
        if table.columns.is_empty() {
            return Err("El respaldo contiene una tabla sin columnas escribibles.".into());
        }
        for column in &table.columns {
            identifier(column)?;
        }
    }
    Ok(())
}

async fn restore(conn: &mut Conn, database: &str, path: &Path, job: &Job) -> Result<u64, String> {
    let file = regular_input(path)?;
    let mut reader = BufReader::new(file);
    let archive: Archive = read_json(&mut reader)?.ok_or("El respaldo está vacío.")?;
    validate_archive(&archive)?;
    archive_mode(conn).await?;
    let destination = identifier(database)?;
    job.phase(Phase::CreatingTables)?;
    conn.query_drop(format!(
        "CREATE DATABASE {destination} CHARACTER SET {} COLLATE {}",
        archive.charset, archive.collation
    ))
    .await
    .map_err(db_error)?;
    let result = restore_created(conn, database, &destination, archive, &mut reader, job).await;
    result.map_err(|error| if error == CANCELLED { error } else { format!("{error} La base nueva puede conservar su estructura y datos. Revisa su contenido antes de eliminarla o volver a intentar.") })
}

async fn restore_created(
    conn: &mut Conn,
    database: &str,
    destination: &str,
    archive: Archive,
    input: &mut impl BufRead,
    job: &Job,
) -> Result<u64, String> {
    conn.query_drop(format!("USE {destination}"))
        .await
        .map_err(db_error)?;
    conn.query_drop("SET SESSION FOREIGN_KEY_CHECKS = 0")
        .await
        .map_err(db_error)?;
    let mut statements = Vec::new();
    for table in &archive.tables {
        job.checkpoint()?;
        // Binary protocol PREPARE accepts a single statement.
        conn.exec_drop(&table.ddl, ()).await.map_err(db_error)?;
        let reference = TableRef {
            name: table.name.clone(),
            database: database.into(),
        };
        let structure = data::describe(conn, &reference).await?;
        let columns = structure
            .columns
            .iter()
            .filter(|column| !column.generated())
            .map(|column| column.name.as_str());
        if !columns.eq(table.columns.iter().map(String::as_str)) {
            return Err(
                "Las columnas del respaldo no coinciden con la definición de la tabla.".into(),
            );
        }
        let names = table
            .columns
            .iter()
            .map(|name| identifier(name))
            .collect::<Result<Vec<_>, _>>()?;
        statements.push(
            conn.prep(insert_sql(&reference.sql()?, &names))
                .await
                .map_err(db_error)?,
        );
    }
    job.phase(Phase::RestoringData)?;
    let mut transaction = conn
        .start_transaction(TxOpts::default())
        .await
        .map_err(db_error)?;
    let mut count = 0;
    loop {
        job.checkpoint()?;
        match read_json(input)?.ok_or("Falta el registro final del respaldo.")? {
            Record::Row { table, values } => {
                let statement = statements
                    .get(table)
                    .ok_or("El respaldo referencia una tabla inexistente.")?;
                let params = values
                    .iter()
                    .map(Cell::parameter)
                    .collect::<Result<Vec<_>, _>>()?;
                transaction
                    .exec_drop(statement, Params::Positional(params))
                    .await
                    .map_err(db_error)?;
                count += 1;
                job.rows(count);
            }
            Record::End { rows } => {
                if rows != count || !input.fill_buf().map_err(file_error)?.is_empty() {
                    return Err("El recuento de filas del respaldo es inválido.".into());
                }
                break;
            }
        }
    }
    for table in &archive.tables {
        let reference = TableRef {
            name: table.name.clone(),
            database: database.into(),
        };
        validate_foreign_keys(&mut transaction, &reference).await?;
    }
    job.phase(Phase::Finalizing)?;
    transaction.commit().await.map_err(db_error)?;
    conn.query_drop("SET SESSION FOREIGN_KEY_CHECKS = 1")
        .await
        .map_err(db_error)?;
    if let Some(source) = archive.source_database.as_deref() {
        job.phase(Phase::RestoringObjects)?;
        programs::restore(conn, &archive.objects, source, database).await?;
    }
    Ok(count)
}

async fn validate_foreign_keys(conn: &mut impl Queryable, table: &TableRef) -> Result<(), String> {
    for key in data::constraints(conn, table).await? {
        if key.kind != "FOREIGN KEY" {
            continue;
        }
        let parent = TableRef {
            database: key
                .referenced_database
                .ok_or("La referencia del respaldo no tiene base.")?,
            name: key
                .referenced_table
                .ok_or("La referencia del respaldo no tiene tabla.")?,
        };
        if parent.database != table.database
            || key.columns.is_empty()
            || key.columns.len() != key.referenced_columns.len()
        {
            return Err("El respaldo contiene una referencia incompatible.".into());
        }
        let mut not_null = Vec::new();
        let mut joins = Vec::new();
        for (child, parent) in key.columns.iter().zip(&key.referenced_columns) {
            let child = identifier(child)?;
            not_null.push(format!("c.{child} IS NOT NULL"));
            joins.push(format!("p.{} = c.{child}", identifier(parent)?));
        }
        let sql = format!(
            "SELECT 1 FROM {} c WHERE {} AND NOT EXISTS (SELECT 1 FROM {} p WHERE {}) LIMIT 1",
            table.sql()?,
            not_null.join(" AND "),
            parent.sql()?,
            joins.join(" AND ")
        );
        if conn
            .query_first::<u8, _>(sql)
            .await
            .map_err(db_error)?
            .is_some()
        {
            return Err(
                "Una fila del respaldo incumple una clave foránea. Se revirtieron los datos."
                    .into(),
            );
        }
    }
    Ok(())
}
