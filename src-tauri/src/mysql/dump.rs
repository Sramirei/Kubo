//! Plain `.sql` dumps, comparable to the export/import screens of phpMyAdmin.
//! The file is read and written as bytes so binary literals from other tools survive.
use super::{
    data::{self, TableRef},
    db_error, identifier, programs,
    transfer_jobs::{Job, Phase, CANCELLED},
};
use mysql_async::{prelude::Queryable, Conn, Row};
use std::io::{BufRead, Read, Write};

const MAX_STATEMENT: usize = 64 * 1024 * 1024;
const INSERT_BYTES: usize = 1024 * 1024;
const INSERT_ROWS: usize = 500;
const SESSION_MODE: &str = "NO_AUTO_VALUE_ON_ZERO";

#[derive(Debug, PartialEq)]
pub(super) struct Statement {
    pub line: u64,
    pub sql: Vec<u8>,
}

/// Incremental splitter with the client-side rules of the `mysql` command:
/// quotes, comments and `DELIMITER`.
pub(super) struct Splitter {
    delimiter: Vec<u8>,
    current: Vec<u8>,
    quote: Option<u8>,
    comment: bool,
    content: bool,
    line: u64,
    start: u64,
}

impl Default for Splitter {
    fn default() -> Self {
        Self {
            delimiter: b";".to_vec(),
            current: Vec::new(),
            quote: None,
            comment: false,
            content: false,
            line: 0,
            start: 0,
        }
    }
}

impl Splitter {
    pub(super) fn push(&mut self, line: &[u8]) -> Result<Vec<Statement>, String> {
        self.line += 1;
        let line = if self.line == 1 {
            line.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(line)
        } else {
            line
        };
        let mut output = Vec::new();
        if !self.content && self.quote.is_none() && !self.comment {
            let text = line.trim_ascii();
            // Client-only marker written by recent mariadb-dump releases.
            if text.starts_with(b"/*M!999999\\-") {
                return Ok(output);
            }
            if text.len() > 10 && text[..10].eq_ignore_ascii_case(b"delimiter ") {
                let delimiter = text[10..].trim_ascii();
                if delimiter.is_empty() || delimiter.len() > 16 || delimiter.contains(&b'\\') {
                    return Err(format!("DELIMITER no válido en la línea {}.", self.line));
                }
                self.delimiter = delimiter.to_vec();
                self.current.clear();
                return Ok(output);
            }
        }
        let mut index = 0;
        while index < line.len() {
            let rest = &line[index..];
            let byte = line[index];
            if self.comment {
                if rest.starts_with(b"*/") {
                    self.comment = false;
                    self.current.extend_from_slice(b"*/");
                    index += 2;
                    continue;
                }
            } else if let Some(quote) = self.quote {
                if byte == b'\\' && quote != b'`' && index + 1 < line.len() {
                    self.current.extend_from_slice(&rest[..2]);
                    index += 2;
                    continue;
                }
                if byte == quote {
                    self.quote = None;
                }
            } else if rest.starts_with(&self.delimiter) {
                self.emit(&mut output);
                index += self.delimiter.len();
                continue;
            } else if byte == b'#'
                || (rest.starts_with(b"--") && rest.get(2).is_none_or(u8::is_ascii_whitespace))
            {
                self.current.push(b'\n');
                break;
            } else if rest.starts_with(b"/*") {
                // `/*! … */` and `/*M! … */` are executed by the server.
                if rest.starts_with(b"/*!") || rest.starts_with(b"/*M!") {
                    self.mark();
                } else {
                    self.comment = true;
                }
                self.current.extend_from_slice(b"/*");
                index += 2;
                continue;
            } else {
                if matches!(byte, b'\'' | b'"' | b'`') {
                    self.quote = Some(byte);
                }
                if !byte.is_ascii_whitespace() {
                    self.mark();
                }
            }
            self.current.push(byte);
            index += 1;
        }
        if self.current.len() > MAX_STATEMENT {
            return Err(format!(
                "La sentencia que empieza en la línea {} supera 64 MiB.",
                self.start
            ));
        }
        if !self.content && !self.comment {
            self.current.clear();
        }
        Ok(output)
    }

    pub(super) fn finish(mut self) -> Result<Option<Statement>, String> {
        if self.quote.is_some() || self.comment {
            return Err(format!(
                "El archivo termina dentro de un texto o comentario sin cerrar (línea {}).",
                self.line
            ));
        }
        let mut output = Vec::new();
        self.emit(&mut output);
        Ok(output.pop())
    }

    fn mark(&mut self) {
        if !self.content {
            self.content = true;
            self.start = self.line;
        }
    }

    fn emit(&mut self, output: &mut Vec<Statement>) {
        if self.content {
            output.push(Statement {
                line: self.start,
                sql: self.current.trim_ascii().to_vec(),
            });
        }
        self.current.clear();
        self.content = false;
    }
}

pub(super) async fn import(
    conn: &mut Conn,
    database: &str,
    input: &mut impl BufRead,
    job: &Job,
) -> Result<u64, String> {
    job.phase(Phase::Importing)?;
    conn.query_drop(format!("USE {}", identifier(database)?))
        .await
        .map_err(db_error)?;
    // Dumps from other tools expect the server defaults, not Kubo's strict editor mode.
    conn.query_drop("SET SESSION sql_mode = @@GLOBAL.sql_mode, SESSION time_zone = @@GLOBAL.time_zone, SESSION lock_wait_timeout = 30, SESSION innodb_lock_wait_timeout = 30")
        .await
        .map_err(db_error)?;
    let mut splitter = Some(Splitter::default());
    let mut line = Vec::new();
    let mut applied = 0;
    while let Some(active) = splitter.as_mut() {
        job.checkpoint()?;
        line.clear();
        let read = Read::take(&mut *input, MAX_STATEMENT as u64 + 1)
            .read_until(b'\n', &mut line)
            .map_err(super::transfer::file_error)?;
        let statements = if read == 0 {
            splitter
                .take()
                .map_or(Ok(None), Splitter::finish)
                .map(|last| last.into_iter().collect::<Vec<_>>())
        } else {
            active.push(&line)
        }
        .map_err(|error| partial(error, applied))?;
        for statement in statements {
            job.checkpoint()?;
            conn.query_drop(statement.sql.as_slice())
                .await
                .map_err(|error| partial(failure(&statement, error), applied))?;
            applied += 1;
            job.rows(applied);
        }
    }
    job.phase(Phase::Finalizing)?;
    conn.query_drop("COMMIT").await.map_err(db_error)?;
    if applied == 0 {
        return Err("El archivo no contiene sentencias SQL.".into());
    }
    Ok(applied)
}

fn failure(statement: &Statement, error: mysql_async::Error) -> String {
    let privileged = matches!(&error, mysql_async::Error::Server(server) if server.code == 1227)
        && statement
            .sql
            .windows(8)
            .any(|window| window.eq_ignore_ascii_case(b"DEFINER="));
    let hint = if privileged {
        " El volcado asigna un DEFINER: conéctate con una cuenta administradora (por ejemplo root) o quita esas cláusulas."
    } else {
        ""
    };
    format!(
        "Falló la sentencia que empieza en la línea {}. {}{hint}",
        statement.line,
        db_error(error)
    )
}

fn partial(error: String, applied: u64) -> String {
    if error == CANCELLED || applied == 0 {
        return error;
    }
    format!("{error} Las {applied} sentencias anteriores ya se ejecutaron; revisa la base antes de reintentar.")
}

fn literal(column: &str, data_type: &str) -> Result<String, String> {
    let name = identifier(column)?;
    let value = match data_type.to_ascii_lowercase().as_str() {
        "binary" | "varbinary" | "tinyblob" | "blob" | "mediumblob" | "longblob" | "geometry"
        | "point" | "linestring" | "polygon" | "multipoint" | "multilinestring"
        | "multipolygon" | "geometrycollection" | "geomcollection" | "vector" => {
            format!("CONCAT('X''', HEX({name}), '''')")
        }
        // HEX of a BIT value may have an odd number of digits; the number reads back exactly.
        "bit" => format!("CONCAT({name} + 0)"),
        "tinyint" | "smallint" | "mediumint" | "int" | "bigint" | "decimal" | "year" => {
            format!("CONCAT({name})")
        }
        // Adding 0e0 prints enough digits to read FLOAT values back unchanged.
        "float" | "double" => format!("CONCAT({name} + 0e0)"),
        _ => format!("QUOTE({name})"),
    };
    Ok(format!("IF({name} IS NULL, 'NULL', {value})"))
}

/// Removes `DEFINER=…` so the dump can be loaded by any local user.
pub(super) fn without_definer(ddl: &str) -> String {
    let Some(start) = ddl.find("DEFINER=`") else {
        return ddl.to_owned();
    };
    let bytes = ddl.as_bytes();
    let mut index = start + "DEFINER=".len();
    loop {
        // One quoted name; doubled backticks stay inside it.
        index += 1;
        while index < bytes.len() {
            if bytes[index] == b'`' {
                if bytes.get(index + 1) != Some(&b'`') {
                    break;
                }
                index += 1;
            }
            index += 1;
        }
        index += 1;
        if bytes.get(index) == Some(&b'@') && bytes.get(index + 1) == Some(&b'`') {
            index += 1;
            continue;
        }
        break;
    }
    let tail = ddl.get(index..).unwrap_or_default().trim_start();
    format!("{}{tail}", &ddl[..start])
}

/// Orders views so that each one is created after the views it reads from.
fn order_views(mut views: Vec<(String, String)>) -> Vec<(String, String)> {
    let mut ordered: Vec<(String, String)> = Vec::new();
    while !views.is_empty() {
        let next = views
            .iter()
            .position(|(name, ddl)| {
                !views.iter().any(|(other, _)| {
                    other != name && ddl.contains(&format!("`{}`", other.replace('`', "``")))
                })
            })
            .unwrap_or(0);
        ordered.push(views.remove(next));
    }
    ordered
}

pub(super) async fn export(
    conn: &mut Conn,
    database: &str,
    output: &mut impl Write,
    job: &Job,
) -> Result<u64, String> {
    job.phase(Phase::Exporting)?;
    let write = super::transfer::file_error;
    conn.query_drop(format!("SET SESSION sql_mode = '{SESSION_MODE}', SESSION time_zone = '+00:00', SESSION sql_quote_show_create = 1"))
        .await
        .map_err(db_error)?;
    conn.query_drop(format!("USE {}", identifier(database)?))
        .await
        .map_err(db_error)?;
    conn.query_drop("SET SESSION TRANSACTION ISOLATION LEVEL REPEATABLE READ")
        .await
        .map_err(db_error)?;
    conn.query_drop("START TRANSACTION WITH CONSISTENT SNAPSHOT, READ ONLY")
        .await
        .map_err(db_error)?;
    let tables: Vec<(String, String)> = conn
        .exec(
            "SELECT TABLE_NAME, TABLE_TYPE FROM information_schema.TABLES WHERE BINARY TABLE_SCHEMA=BINARY ? ORDER BY TABLE_NAME",
            (database,),
        )
        .await
        .map_err(db_error)?;
    if let Some((name, kind)) = tables
        .iter()
        .find(|(_, kind)| kind != "BASE TABLE" && kind != "VIEW")
    {
        return Err(format!(
            "El volcado todavía no admite el objeto {name} ({kind})."
        ));
    }
    writeln!(output, "-- Volcado SQL generado por Kubo\n-- Base de origen: {}\n\nSET NAMES utf8mb4;\nSET FOREIGN_KEY_CHECKS = 0;\nSET UNIQUE_CHECKS = 0;\nSET SESSION sql_mode = '{SESSION_MODE}';\nSET time_zone = '+00:00';", database.replace(['\r', '\n'], " ")).map_err(write)?;
    let mut count = 0;
    for (name, _) in tables.iter().filter(|(_, kind)| kind == "BASE TABLE") {
        job.checkpoint()?;
        let quoted = identifier(name)?;
        let (_, ddl): (String, String) = conn
            .query_first(format!("SHOW CREATE TABLE {quoted}"))
            .await
            .map_err(db_error)?
            .ok_or("No se pudo obtener la definición de una tabla.")?;
        writeln!(output, "\n{ddl};").map_err(write)?;
        let structure = data::describe(
            conn,
            &TableRef {
                database: database.into(),
                name: name.clone(),
            },
        )
        .await?;
        let columns = structure
            .columns
            .iter()
            .filter(|column| !column.generated())
            .collect::<Vec<_>>();
        let names = columns
            .iter()
            .map(|column| identifier(&column.name))
            .collect::<Result<Vec<_>, _>>()?
            .join(", ");
        let literals = columns
            .iter()
            .map(|column| literal(&column.name, &column.data_type))
            .collect::<Result<Vec<_>, _>>()?
            .join(", ");
        let header = format!("INSERT INTO {quoted} ({names}) VALUES\n");
        let mut batch = Vec::new();
        let mut size = 0;
        let mut rows = conn
            .query_iter(format!("SELECT {literals} FROM {quoted}"))
            .await
            .map_err(db_error)?;
        while let Some(row) = rows.next().await.map_err(db_error)? {
            job.checkpoint()?;
            let tuple = tuple(row)?;
            size += tuple.len();
            batch.push(tuple);
            count += 1;
            job.rows(count);
            if batch.len() >= INSERT_ROWS || size >= INSERT_BYTES {
                flush(output, &header, &mut batch)?;
                size = 0;
            }
        }
        drop(rows);
        flush(output, &header, &mut batch)?;
    }

    let objects = programs::collect(conn, database).await?;
    let views = objects
        .iter()
        .filter(|object| object.is_view())
        .map(|object| (object.name.clone(), without_definer(&object.ddl)))
        .collect();
    // Routines first: views may call functions.
    for object in objects.iter().filter(|object| object.is_routine()) {
        program(output, &object.sql_mode, &without_definer(&object.ddl))?;
    }
    for (_, ddl) in order_views(views) {
        writeln!(output, "\n{ddl};").map_err(write)?;
    }
    for object in objects
        .iter()
        .filter(|object| !object.is_view() && !object.is_routine())
    {
        program(output, &object.sql_mode, &without_definer(&object.ddl))?;
    }
    job.phase(Phase::Finalizing)?;
    conn.query_drop("COMMIT").await.map_err(db_error)?;
    writeln!(
        output,
        "\nSET FOREIGN_KEY_CHECKS = 1;\nSET UNIQUE_CHECKS = 1;"
    )
    .map_err(write)?;
    Ok(count)
}

fn tuple(row: Row) -> Result<Vec<u8>, String> {
    let mut tuple = vec![b'('];
    for (index, value) in row.unwrap().into_iter().enumerate() {
        let mysql_async::Value::Bytes(bytes) = value else {
            // QUOTE and HEX return NULL when the literal exceeds max_allowed_packet.
            return Err(
                "Un valor supera el tamaño máximo de paquete del servidor y no se pudo exportar."
                    .into(),
            );
        };
        if index > 0 {
            tuple.extend_from_slice(b", ");
        }
        tuple.extend(bytes);
    }
    tuple.push(b')');
    Ok(tuple)
}

fn flush(output: &mut impl Write, header: &str, batch: &mut Vec<Vec<u8>>) -> Result<(), String> {
    if batch.is_empty() {
        return Ok(());
    }
    let write = super::transfer::file_error;
    output.write_all(b"\n").map_err(write)?;
    output.write_all(header.as_bytes()).map_err(write)?;
    output.write_all(&batch.join(&b",\n"[..])).map_err(write)?;
    output.write_all(b";\n").map_err(write)?;
    batch.clear();
    Ok(())
}

fn program(output: &mut impl Write, sql_mode: &str, ddl: &str) -> Result<(), String> {
    if ddl.contains("$$") {
        return Err("Un objeto programable usa $$ y no se puede delimitar en el volcado.".into());
    }
    if !sql_mode
        .bytes()
        .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || b"_,".contains(&byte))
    {
        return Err("El servidor devolvió un sql_mode inesperado.".into());
    }
    writeln!(
        output,
        "\nSET SESSION sql_mode = '{sql_mode}';\nDELIMITER $$\n{ddl}$$\nDELIMITER ;\nSET SESSION sql_mode = '{SESSION_MODE}';"
    )
    .map_err(super::transfer::file_error)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn split(text: &[u8]) -> Result<Vec<(u64, String)>, String> {
        let mut splitter = Splitter::default();
        let mut found = Vec::new();
        for line in text.split_inclusive(|byte| *byte == b'\n') {
            found.extend(splitter.push(line)?);
        }
        found.extend(splitter.finish()?);
        Ok(found
            .into_iter()
            .map(|s| (s.line, String::from_utf8_lossy(&s.sql).into_owned()))
            .collect())
    }

    #[test]
    fn splitter_respects_quotes_comments_and_delimiters() {
        let found = split(
            b"\xef\xbb\xbf-- a; comment\n# another;\n/* block;\n */\nSELECT ';\\';', \"a;b\", `c;d`;SELECT 2--3\n;\n/*!40101 SET NAMES utf8 */;\nDELIMITER $$\nCREATE TRIGGER t BEFORE INSERT ON x FOR EACH ROW BEGIN SET @a = 1; END$$\ndelimiter ;\nSELECT 'multi\nline;'; SELECT 3",
        )
        .unwrap();
        let sql = found
            .iter()
            .map(|(_, sql)| sql.as_str())
            .collect::<Vec<_>>();
        assert_eq!(sql.len(), 6, "{sql:?}");
        assert!(sql[0].ends_with("SELECT ';\\';', \"a;b\", `c;d`"));
        assert_eq!(found[0].0, 5);
        assert_eq!(sql[1], "SELECT 2--3");
        assert_eq!(sql[2], "/*!40101 SET NAMES utf8 */");
        assert!(sql[3].starts_with("CREATE TRIGGER") && sql[3].ends_with("END"));
        assert_eq!(sql[4], "SELECT 'multi\nline;'");
        assert_eq!(sql[5], "SELECT 3");
    }

    #[test]
    fn splitter_skips_empty_input_and_rejects_unclosed_text() {
        assert!(split(b"-- nothing\n\n/* here */\n;;\n").unwrap().is_empty());
        assert!(
            split(b"/*M!999999\\- enable the sandbox mode */ \nSELECT 1;").unwrap()[0]
                .1
                .starts_with("SELECT")
        );
        assert!(split(b"SELECT 'open;\n").is_err());
        assert!(split(b"SELECT 1; /* open").is_err());
    }

    #[test]
    fn definer_is_removed_and_views_follow_their_dependencies() {
        assert_eq!(
            without_definer("CREATE ALGORITHM=UNDEFINED DEFINER=`a``b`@`%` SQL SECURITY DEFINER VIEW `v` AS select 1"),
            "CREATE ALGORITHM=UNDEFINED SQL SECURITY DEFINER VIEW `v` AS select 1"
        );
        assert_eq!(
            without_definer("CREATE DEFINER=`root`@`localhost` PROCEDURE `p`() SELECT 1"),
            "CREATE PROCEDURE `p`() SELECT 1"
        );
        let ordered = order_views(vec![
            ("a".into(), "VIEW `a` AS select * from `b`".into()),
            ("b".into(), "VIEW `b` AS select 1".into()),
        ]);
        assert_eq!(ordered[0].0, "b");
    }
}
