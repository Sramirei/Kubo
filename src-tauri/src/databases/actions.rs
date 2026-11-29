use super::*;
use bytes::Bytes;
use futures_util::{SinkExt, TryStreamExt};
use std::{collections::HashSet, io::Write, path::Path};

const IMPORT_BYTES: usize = 8 * 1024 * 1024;
const IMPORT_ROWS: u64 = 100_000;

fn csv_text(input: &str) -> Result<&str, String> {
    if input.len() > IMPORT_BYTES {
        return Err("El CSV supera 8 MiB. Divide el archivo antes de importar.".into());
    }
    let text = input.strip_prefix('\u{feff}').unwrap_or(input);
    if text.is_empty() || text.contains('\0') {
        return Err("El CSV está vacío o contiene bytes NUL no válidos.".into());
    }
    Ok(text)
}

// csv::Reader deliberately tolerates malformed quoting and skips empty lines.
// Reject those before preview so COPY and the preview interpret identical records.
fn validate_csv_syntax(text: &str) -> Result<(), String> {
    let mut quoted = false;
    let mut after_quote = false;
    let mut field_start = true;
    let mut record_started = false;
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if quoted {
            if ch == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                } else {
                    quoted = false;
                    after_quote = true;
                }
            }
            continue;
        }
        match ch {
            '"' if field_start && !after_quote => {
                quoted = true;
                field_start = false;
                record_started = true;
            }
            ',' => {
                field_start = true;
                after_quote = false;
                record_started = true;
            }
            '\r' | '\n' => {
                if !record_started {
                    return Err("CSV inválido: elimina las líneas vacías entre registros.".into());
                }
                if ch == '\r' && chars.peek() == Some(&'\n') {
                    chars.next();
                }
                field_start = true;
                after_quote = false;
                record_started = false;
            }
            '"' => {
                return Err(
                    "CSV inválido: una comilla debe abrir un campo o escaparse como dos comillas."
                        .into(),
                )
            }
            _ if after_quote => {
                return Err(
                    "CSV inválido: hay texto después de cerrar las comillas de un campo.".into(),
                )
            }
            _ => {
                field_start = false;
                record_started = true;
            }
        }
    }
    if quoted {
        return Err("CSV inválido: faltan comillas de cierre.".into());
    }
    Ok(())
}

fn parse_csv(text: &str, columns: &[ColumnInfo]) -> Result<CsvPreview, String> {
    let text = csv_text(text)?;
    validate_csv_syntax(text)?;
    let mut reader = csv::ReaderBuilder::new().from_reader(text.as_bytes());
    let header = reader
        .headers()
        .map_err(|_| "No se pudo leer la cabecera CSV.".to_owned())?
        .clone();
    if header.is_empty() || header.len() > 200 {
        return Err("La cabecera CSV debe tener entre 1 y 200 columnas.".into());
    }
    let mut names = HashSet::new();
    for name in &header {
        if !names.insert(name) {
            return Err("La cabecera CSV contiene columnas duplicadas.".into());
        }
        let column = columns.iter().find(|c| c.name == name)
            .ok_or_else(|| "La cabecera CSV contiene columnas desconocidas. Usa los nombres exactos de Estructura.".to_owned())?;
        if column.generated {
            return Err("El CSV incluye columnas generadas por PostgreSQL. Elimina esas columnas y sus valores antes de importar.".into());
        }
    }
    let mut rows = 0;
    let mut sample = Vec::new();
    let mut record = csv::StringRecord::new();
    while reader.read_record(&mut record).map_err(|_| {
        "CSV inválido: revisa las comillas y el número de campos de cada fila.".to_owned()
    })? {
        rows += 1;
        if rows > IMPORT_ROWS {
            return Err("El CSV supera 100000 filas. Divide el archivo antes de importar.".into());
        }
        if sample.len() < 5 {
            sample.push(
                record
                    .iter()
                    .map(|v| v.chars().take(256).collect())
                    .collect(),
            );
        }
    }
    Ok(CsvPreview {
        columns: header.iter().map(str::to_owned).collect(),
        rows,
        sample,
    })
}

async fn import_columns(client: &Client, table: &TableRef) -> Result<Vec<ColumnInfo>, String> {
    let (_, kind) = postgres::relation(client, table).await?;
    if !matches!(kind.as_str(), "r" | "p") {
        return Err(
            "La importación CSV requiere una tabla; las vistas son solo de exportación.".into(),
        );
    }
    postgres::describe(client, table).await
}

pub(super) async fn preview_import(
    client: &Client,
    input: &CsvImportInput,
) -> Result<CsvPreview, String> {
    csv_text(&input.csv)?;
    parse_csv(&input.csv, &import_columns(client, &input.table).await?)
}

async fn finish<T>(client: &Client, result: Result<T, String>) -> Result<T, String> {
    match result {
        Ok(value) => match client.batch_execute("COMMIT").await {
            Ok(()) => Ok(value),
            Err(error) => {
                let _ = client.batch_execute("ROLLBACK").await;
                Err(db_error(error))
            }
        },
        Err(error) => {
            let _ = client.batch_execute("ROLLBACK").await;
            Err(error)
        }
    }
}

async fn begin(client: &Client) -> Result<(), String> {
    client
        .batch_execute("BEGIN; SET LOCAL statement_timeout=120000")
        .await
        .map_err(db_error)
}

pub(super) async fn import_csv(client: &Client, input: &CsvImportInput) -> Result<u64, String> {
    // Validate before acquiring a database lock, then recheck metadata under that lock.
    preview_import(client, input).await?;
    begin(client).await?;
    let result = async {
        client
            .batch_execute(&format!(
                "LOCK TABLE {} IN ROW EXCLUSIVE MODE",
                qualified(&input.table)
            ))
            .await
            .map_err(db_error)?;
        let preview = parse_csv(&input.csv, &import_columns(client, &input.table).await?)?;
        let columns = preview
            .columns
            .iter()
            .map(|v| quote_ident(v))
            .collect::<Vec<_>>()
            .join(",");
        let sink = client
            .copy_in(&format!(
                "COPY {} ({columns}) FROM STDIN WITH (FORMAT CSV, HEADER TRUE, NULL '\\N')",
                qualified(&input.table)
            ))
            .await
            .map_err(db_error)?;
        futures_util::pin_mut!(sink);
        // Stream bounded chunks. Parsing retains only one record plus five clipped samples.
        for chunk in csv_text(&input.csv)?.as_bytes().chunks(65536) {
            sink.send(Bytes::copy_from_slice(chunk))
                .await
                .map_err(db_error)?;
        }
        let inserted = sink.finish().await.map_err(db_error)?;
        if inserted != preview.rows {
            return Err("PostgreSQL no leyó todas las filas CSV. Revisa marcadores de fin de datos y vuelve a importar; no se guardó ninguna fila.".into());
        }
        Ok(inserted)
    }
    .await;
    finish(client, result).await
}

pub(super) async fn export_csv(
    client: &Client,
    table: &TableRef,
    path: &Path,
) -> Result<CsvExport, String> {
    postgres::relation(client, table).await?;
    if !path.is_absolute() || path.file_name().is_none() {
        return Err("Selecciona un archivo de destino válido.".into());
    }
    let parent = path
        .parent()
        .ok_or("Selecciona una carpeta de destino válida.")?;
    let mut file = tempfile::Builder::new()
        .prefix(".kubo-export-")
        .tempfile_in(parent)
        .map_err(|_| {
            "No se pudo crear el archivo temporal en la carpeta seleccionada.".to_owned()
        })?;
    begin(client).await?;
    let result = async {
        // SELECT form supports ordinary/partitioned tables, views and materialized views.
        let stream = client.copy_out(&format!("COPY (SELECT * FROM {}) TO STDOUT WITH (FORMAT CSV, HEADER TRUE, NULL '\\N', FORCE_QUOTE *)", qualified(table))).await.map_err(db_error)?;
        futures_util::pin_mut!(stream);
        let mut bytes = 0;
        let mut lines = 0_u64;
        let mut quoted = false;
        while let Some(chunk) = stream.try_next().await.map_err(db_error)? {
            file.write_all(&chunk).map_err(|_| "No se pudo escribir el CSV. Comprueba espacio y permisos; el destino anterior se conserva.".to_owned())?;
            bytes += chunk.len() as u64;
            // COPY may split quoted records across chunks. Only unquoted LF ends a record.
            for byte in chunk {
                match byte {
                    b'"' => quoted = !quoted,
                    b'\n' if !quoted => lines += 1,
                    _ => (),
                }
            }
        }
        file.flush().and_then(|_| file.as_file().sync_all()).map_err(|_| "No se pudo completar la escritura del CSV.".to_owned())?;
        Ok(CsvExport { cancelled: false, rows: lines.saturating_sub(1), bytes })
    }.await;
    let report = finish(client, result).await?;
    file.persist(path).map_err(|_| {
        "No se pudo publicar el CSV. Comprueba los permisos de la carpeta seleccionada.".to_owned()
    })?;
    Ok(report)
}

fn validate_name(name: &str) -> Result<(), String> {
    if name.is_empty() || name.len() > 63 || name.contains('\0') {
        return Err("El nombre debe tener entre 1 y 63 bytes UTF-8 y no contener NUL.".into());
    }
    Ok(())
}

pub(super) async fn table_operation(
    client: &Client,
    input: &TableOperationInput,
) -> Result<(), String> {
    let (_, kind) = postgres::relation(client, &input.table).await?;
    let object = match kind.as_str() {
        "r" | "p" => "TABLE",
        "v" => "VIEW",
        "m" => "MATERIALIZED VIEW",
        _ => return Err("Objeto no compatible.".into()),
    };
    let table = qualified(&input.table);
    let sql = match input.operation {
        TableOperation::Rename => {
            let name = input
                .new_name
                .as_deref()
                .ok_or("Introduce el nuevo nombre.")?;
            validate_name(name)?;
            format!("ALTER {object} {table} RENAME TO {}", quote_ident(name))
        }
        TableOperation::Truncate => {
            if !matches!(kind.as_str(), "r" | "p") {
                return Err("Solo se pueden vaciar tablas.".into());
            }
            format!("TRUNCATE TABLE {table} CONTINUE IDENTITY RESTRICT")
        }
        TableOperation::Drop => format!("DROP {object} {table} RESTRICT"),
    };
    client.batch_execute(&sql).await.map_err(db_error)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn columns() -> Vec<ColumnInfo> {
        vec![ColumnInfo {
            name: "nombre".into(),
            data_type: "text".into(),
            nullable: true,
            default_value: None,
            primary_key: false,
            generated: false,
            type_sql: "text".into(),
        }]
    }
    #[test]
    fn validates_csv_headers_and_bounds() {
        let columns = columns();
        assert_eq!(
            parse_csv("\u{feff}nombre\n\"Lucía,\n\"\"sí\"\"\"\n", &columns)
                .unwrap()
                .rows,
            1
        );
        for invalid in [
            "",
            "nombre,nombre\nx,y\n",
            "desconocida\nx\n",
            "nombre\nx,y\n",
            "nombre\nx\0\n",
            "nombre\n\"sin cierre",
            "nombre\n\n",
            "nombre\na\"b\n",
            "nombre\n\"a\"b\n",
        ] {
            assert!(parse_csv(invalid, &columns).is_err(), "{invalid:?}");
        }
        assert!(parse_csv(&"x".repeat(IMPORT_BYTES + 1), &columns).is_err());
        assert!(parse_csv(&format!("nombre\n{}", "x\n".repeat(100001)), &columns).is_err());
        let preview = parse_csv(&format!("nombre\n{}\n", "á".repeat(300)), &columns).unwrap();
        assert_eq!(preview.sample[0][0].chars().count(), 256);
        let mut generated = columns;
        generated[0].generated = true;
        assert!(parse_csv("nombre\nx\n", &generated)
            .unwrap_err()
            .contains("generadas"));
    }
    #[test]
    fn identifier_length_is_in_bytes() {
        assert!(validate_name(&"á".repeat(32)).is_err());
        assert!(validate_name("a\0b").is_err());
        assert!(validate_name("\"; DROP TABLE prueba;--").is_ok());
    }
}
