use super::{db_error, identifier, writable_database};
use mysql_async::{
    consts::{ColumnFlags, ColumnType},
    prelude::Queryable,
    Conn, Params, Row, TxOpts, Value,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

const MAX_CELL_BYTES: usize = 16 * 1024;
pub const MAX_PAGE_BYTES: usize = 4 * 1024 * 1024;

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TableRef {
    pub database: String,
    pub name: String,
}

impl TableRef {
    pub(super) fn sql(&self) -> Result<String, String> {
        Ok(format!(
            "{}.{}",
            identifier(&self.database)?,
            identifier(&self.name)?
        ))
    }

    fn confirmed(&self, confirmation: &str) -> Result<(), String> {
        if confirmation != format!("{}.{}", self.database, self.name) {
            return Err("Escribe el nombre completo de la tabla de destino.".into());
        }
        Ok(())
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ColumnInfo {
    pub name: String,
    pub data_type: String,
    pub column_type: String,
    pub nullable: bool,
    pub default_value: Option<String>,
    pub extra: String,
}

impl ColumnInfo {
    pub fn generated(&self) -> bool {
        let extra = self.extra.to_ascii_uppercase();
        extra.contains("VIRTUAL GENERATED")
            || extra.contains("STORED GENERATED")
            || extra.contains("PERSISTENT GENERATED")
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Structure {
    pub kind: String,
    pub engine: Option<String>,
    pub columns: Vec<ColumnInfo>,
    pub primary_key: Vec<String>,
    indexes: Vec<Index>,
    pub(super) constraints: Vec<Constraint>,
    pub editable: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Index {
    name: String,
    unique: bool,
    method: String,
    columns: Vec<Option<String>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Constraint {
    pub name: String,
    pub kind: String,
    pub columns: Vec<String>,
    pub referenced_database: Option<String>,
    pub referenced_table: Option<String>,
    pub referenced_columns: Vec<String>,
    update_rule: Option<String>,
    delete_rule: Option<String>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(tag = "kind", content = "value", rename_all = "camelCase")]
pub enum Cell {
    Null,
    Text(String),
    Binary(String),
    Integer(String),
    Unsigned(String),
    Decimal(String),
    Float(String),
    Temporal(String),
    Preview(String),
}

fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut result = String::with_capacity(bytes.len() * 2);
    for &byte in bytes {
        result.push(DIGITS[usize::from(byte >> 4)] as char);
        result.push(DIGITS[usize::from(byte & 15)] as char);
    }
    result
}

fn unhex(text: &str) -> Result<Vec<u8>, String> {
    fn digit(byte: u8) -> Option<u8> {
        let value = match byte {
            b'0'..=b'9' => byte - b'0',
            b'a'..=b'f' => byte - b'a' + 10,
            b'A'..=b'F' => byte - b'A' + 10,
            _ => return None,
        };
        Some(value)
    }
    let bytes = text.as_bytes();
    if !bytes.len().is_multiple_of(2) {
        return Err("Escribe el valor binario en hexadecimal con dos dígitos por byte.".into());
    }
    bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| {
            let (Some(high), Some(low)) = (digit(pair[0]), digit(pair[1])) else {
                return Err("Escribe el valor binario en hexadecimal.".into());
            };
            Ok((high << 4) | low)
        })
        .collect()
}

impl Cell {
    fn text(&self) -> Option<&str> {
        match self {
            Self::Null => None,
            Self::Text(value)
            | Self::Binary(value)
            | Self::Integer(value)
            | Self::Unsigned(value)
            | Self::Decimal(value)
            | Self::Float(value)
            | Self::Temporal(value)
            | Self::Preview(value) => Some(value),
        }
    }

    pub(super) fn size(&self) -> usize {
        self.text()
            .map_or(16, |text| text.len().saturating_mul(6) + 32)
    }

    pub(super) fn parameter(&self) -> Result<Value, String> {
        match self {
            Self::Null => Ok(Value::NULL),
            Self::Binary(input) => Ok(Value::Bytes(unhex(input)?)),
            Self::Preview(_) => Err("Una vista previa no contiene el valor completo.".into()),
            value => Ok(Value::Bytes(
                value.text().unwrap_or_default().as_bytes().to_vec(),
            )),
        }
    }

    pub(super) fn csv(&self) -> String {
        match self {
            Self::Null => "\\N".into(),
            Self::Binary(value) => format!("\\x{value}"),
            value => {
                let text = value.text().unwrap_or_default();
                if text.starts_with('\\') {
                    format!("\\{text}")
                } else {
                    text.into()
                }
            }
        }
    }

    pub(super) fn from_csv(text: &str) -> Result<Value, String> {
        if text == "\\N" {
            Ok(Value::NULL)
        } else if let Some(value) = text.strip_prefix("\\x") {
            Ok(Value::Bytes(unhex(value)?))
        } else {
            Ok(Value::Bytes(
                text.strip_prefix("\\\\")
                    .map_or(text, |_| &text[1..])
                    .as_bytes()
                    .to_vec(),
            ))
        }
    }
}

fn bytes_cell(bytes: &[u8], column: &mysql_async::Column) -> Cell {
    use ColumnType::*;
    let kind = column.column_type();
    let binary = match kind {
        MYSQL_TYPE_BIT | MYSQL_TYPE_GEOMETRY | MYSQL_TYPE_VECTOR => true,
        MYSQL_TYPE_VARCHAR
        | MYSQL_TYPE_VAR_STRING
        | MYSQL_TYPE_STRING
        | MYSQL_TYPE_TINY_BLOB
        | MYSQL_TYPE_MEDIUM_BLOB
        | MYSQL_TYPE_LONG_BLOB
        | MYSQL_TYPE_BLOB => column.character_set() == 63,
        _ => false,
    };
    if binary {
        return Cell::Binary(hex(bytes));
    }
    let Ok(text) = std::str::from_utf8(bytes) else {
        return Cell::Binary(hex(bytes));
    };
    match kind {
        MYSQL_TYPE_DECIMAL | MYSQL_TYPE_NEWDECIMAL => Cell::Decimal(text.into()),
        MYSQL_TYPE_TINY | MYSQL_TYPE_SHORT | MYSQL_TYPE_LONG | MYSQL_TYPE_INT24
        | MYSQL_TYPE_LONGLONG | MYSQL_TYPE_YEAR => {
            if column.flags().contains(ColumnFlags::UNSIGNED_FLAG) {
                Cell::Unsigned(text.into())
            } else {
                Cell::Integer(text.into())
            }
        }
        MYSQL_TYPE_FLOAT | MYSQL_TYPE_DOUBLE => Cell::Float(text.into()),
        MYSQL_TYPE_DATE
        | MYSQL_TYPE_DATETIME
        | MYSQL_TYPE_TIMESTAMP
        | MYSQL_TYPE_TIME
        | MYSQL_TYPE_NEWDATE
        | MYSQL_TYPE_DATETIME2
        | MYSQL_TYPE_TIMESTAMP2
        | MYSQL_TYPE_TIME2 => Cell::Temporal(text.into()),
        _ => Cell::Text(text.into()),
    }
}

fn cell(value: &Value, column: &mysql_async::Column, preview: bool) -> Cell {
    match value {
        Value::NULL => Cell::Null,
        Value::Bytes(bytes) if preview && bytes.len() > MAX_CELL_BYTES => {
            let preview = bytes_cell(&bytes[..bytes.len().min(1200)], column);
            Cell::Preview(preview.text().unwrap_or_default().into())
        }
        Value::Bytes(bytes) => bytes_cell(bytes, column),
        Value::Int(value) => Cell::Integer(value.to_string()),
        Value::UInt(value) => Cell::Unsigned(value.to_string()),
        Value::Float(value) => Cell::Float(value.to_string()),
        Value::Double(value) => Cell::Float(value.to_string()),
        Value::Date(year, month, day, hour, minute, second, micros) => {
            let day = format!("{year:04}-{month:02}-{day:02}");
            if matches!(
                column.column_type(),
                ColumnType::MYSQL_TYPE_DATE | ColumnType::MYSQL_TYPE_NEWDATE
            ) {
                Cell::Temporal(day)
            } else {
                Cell::Temporal(format!(
                    "{day} {hour:02}:{minute:02}:{second:02}.{micros:06}"
                ))
            }
        }
        Value::Time(negative, days, hour, minute, second, micros) => {
            let sign = if *negative { "-" } else { "" };
            let hours = u64::from(*days) * 24 + u64::from(*hour);
            Cell::Temporal(format!(
                "{sign}{hours:02}:{minute:02}:{second:02}.{micros:06}"
            ))
        }
    }
}

pub(super) fn row_cells(row: &Row, preview: bool) -> Vec<Cell> {
    row.columns_ref()
        .iter()
        .enumerate()
        .map(|(index, column)| cell(row.as_ref(index).unwrap_or(&Value::NULL), column, preview))
        .collect()
}

pub(super) async fn catalog(conn: &mut Conn) -> Result<Vec<super::DatabaseInfo>, String> {
    let databases: Vec<String> = conn
        .query("SELECT SCHEMA_NAME FROM information_schema.SCHEMATA ORDER BY SCHEMA_NAME")
        .await
        .map_err(db_error)?;
    let tables: Vec<(String, String, String, Option<String>)> = conn.query(
        "SELECT TABLE_SCHEMA,TABLE_NAME,TABLE_TYPE,ENGINE FROM information_schema.TABLES ORDER BY TABLE_SCHEMA,TABLE_NAME"
    ).await.map_err(db_error)?;
    let mut tables_by_db = BTreeMap::<_, Vec<_>>::new();
    for (database, name, kind, engine) in tables {
        tables_by_db
            .entry(database)
            .or_default()
            .push(super::TableInfo { name, kind, engine });
    }
    Ok(databases
        .into_iter()
        .map(|name| super::DatabaseInfo {
            tables: tables_by_db.remove(&name).unwrap_or_default(),
            name,
        })
        .collect())
}

pub(super) async fn describe(
    conn: &mut impl Queryable,
    table: &TableRef,
) -> Result<Structure, String> {
    table.sql()?;
    let params = (&table.database, &table.name);
    let (kind, engine): (String, Option<String>) = conn.exec_first(
        "SELECT TABLE_TYPE,ENGINE FROM information_schema.TABLES WHERE BINARY TABLE_SCHEMA=BINARY ? AND BINARY TABLE_NAME=BINARY ?", params
    ).await.map_err(db_error)?.ok_or("La tabla o vista no está disponible en esta conexión.")?;
    type ColumnRow = (String, String, String, String, Option<String>, String);
    let columns: Vec<ColumnRow> = conn.exec(
        "SELECT COLUMN_NAME,DATA_TYPE,COLUMN_TYPE,IS_NULLABLE,COLUMN_DEFAULT,EXTRA FROM information_schema.COLUMNS WHERE BINARY TABLE_SCHEMA=BINARY ? AND BINARY TABLE_NAME=BINARY ? ORDER BY ORDINAL_POSITION", params
    ).await.map_err(db_error)?;
    let columns = columns
        .into_iter()
        .map(
            |(name, data_type, column_type, nullable, default_value, extra)| ColumnInfo {
                name,
                data_type,
                column_type,
                nullable: nullable == "YES",
                default_value,
                extra,
            },
        )
        .collect::<Vec<_>>();
    let records: Vec<(String, u64, String, Option<String>)> = conn.exec(
        "SELECT INDEX_NAME,NON_UNIQUE,INDEX_TYPE,COLUMN_NAME FROM information_schema.STATISTICS WHERE BINARY TABLE_SCHEMA=BINARY ? AND BINARY TABLE_NAME=BINARY ? ORDER BY INDEX_NAME,SEQ_IN_INDEX", params
    ).await.map_err(db_error)?;
    let mut indexes = BTreeMap::new();
    for (name, non_unique, method, column) in records {
        indexes
            .entry(name.clone())
            .or_insert_with(|| Index {
                name,
                unique: non_unique == 0,
                method,
                columns: Vec::new(),
            })
            .columns
            .push(column);
    }
    let primary_key = indexes
        .get("PRIMARY")
        .and_then(|index| index.columns.iter().cloned().collect())
        .unwrap_or_default();
    let constraints = constraints(conn, table).await?;
    let editable = kind == "BASE TABLE"
        && engine.as_deref() == Some("InnoDB")
        && writable_database(&table.database).is_ok();
    Ok(Structure {
        kind,
        engine,
        columns,
        primary_key,
        indexes: indexes.into_values().collect(),
        constraints,
        editable,
    })
}

pub(super) async fn constraints(
    conn: &mut impl Queryable,
    table: &TableRef,
) -> Result<Vec<Constraint>, String> {
    type ConstraintRow = (
        String,
        String,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
    );
    let records: Vec<ConstraintRow> = conn.exec(
        "SELECT c.CONSTRAINT_NAME,c.CONSTRAINT_TYPE,k.COLUMN_NAME,k.REFERENCED_TABLE_SCHEMA,k.REFERENCED_TABLE_NAME,k.REFERENCED_COLUMN_NAME,r.UPDATE_RULE,r.DELETE_RULE
         FROM information_schema.TABLE_CONSTRAINTS c
         LEFT JOIN information_schema.KEY_COLUMN_USAGE k ON BINARY k.CONSTRAINT_SCHEMA=BINARY c.CONSTRAINT_SCHEMA AND BINARY k.TABLE_NAME=BINARY c.TABLE_NAME AND BINARY k.CONSTRAINT_NAME=BINARY c.CONSTRAINT_NAME
         LEFT JOIN information_schema.REFERENTIAL_CONSTRAINTS r ON BINARY r.CONSTRAINT_SCHEMA=BINARY c.CONSTRAINT_SCHEMA AND BINARY r.TABLE_NAME=BINARY c.TABLE_NAME AND BINARY r.CONSTRAINT_NAME=BINARY c.CONSTRAINT_NAME AND c.CONSTRAINT_TYPE='FOREIGN KEY'
         WHERE BINARY c.TABLE_SCHEMA=BINARY ? AND BINARY c.TABLE_NAME=BINARY ?
         ORDER BY c.CONSTRAINT_NAME,k.ORDINAL_POSITION",
        (&table.database, &table.name),
    ).await.map_err(db_error)?;
    let mut constraints = BTreeMap::new();
    for (
        name,
        kind,
        column,
        referenced_database,
        referenced_table,
        referenced,
        update_rule,
        delete_rule,
    ) in records
    {
        let constraint = constraints
            .entry(name.clone())
            .or_insert_with(|| Constraint {
                name,
                kind,
                columns: Vec::new(),
                referenced_database,
                referenced_table,
                referenced_columns: Vec::new(),
                update_rule,
                delete_rule,
            });
        constraint.columns.extend(column);
        constraint.referenced_columns.extend(referenced);
    }
    Ok(constraints.into_values().collect())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReadInput {
    pub connection_id: String,
    pub table: TableRef,
    pub offset: u32,
    pub limit: u32,
    pub sort: Option<Sort>,
    pub filter: Option<Filter>,
}

#[derive(Deserialize)]
pub struct Sort {
    column: String,
    descending: bool,
}

#[derive(Deserialize)]
pub struct Filter {
    column: String,
    value: Cell,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    pub structure: Structure,
    pub rows: Vec<Vec<Cell>>,
    pub next_offset: Option<u32>,
}

fn verify_column<'a>(structure: &'a Structure, name: &str) -> Result<&'a ColumnInfo, String> {
    structure
        .columns
        .iter()
        .find(|column| column.name == name)
        .ok_or_else(|| "La columna ya no está disponible.".into())
}

pub(super) fn column_list<'a>(
    columns: impl IntoIterator<Item = &'a ColumnInfo>,
) -> Result<String, String> {
    columns
        .into_iter()
        .map(|column| identifier(&column.name))
        .collect::<Result<Vec<_>, _>>()
        .map(|list| list.join(", "))
}

pub(super) async fn read(conn: &mut Conn, input: ReadInput) -> Result<Page, String> {
    if !(1..=200).contains(&input.limit) {
        return Err("El tamaño de página debe estar entre 1 y 200.".into());
    }
    let structure = describe(conn, &input.table).await?;
    let mut sql = format!(
        "SELECT {} FROM {}",
        column_list(&structure.columns)?,
        input.table.sql()?
    );
    let mut params = Vec::new();
    if let Some(filter) = input.filter {
        let column = verify_column(&structure, &filter.column)?;
        let (predicate, parameter) = equality(column, &filter.value)?;
        sql.push_str(" WHERE ");
        sql.push_str(&predicate);
        params.push(parameter);
    }
    let mut order_by = Vec::new();
    let mut seen = BTreeSet::new();
    if let Some(sort) = input.sort {
        verify_column(&structure, &sort.column)?;
        order_by.push(format!(
            "{} {}",
            identifier(&sort.column)?,
            if sort.descending { "DESC" } else { "ASC" }
        ));
        seen.insert(sort.column);
    }
    for name in &structure.primary_key {
        if !seen.contains(name) {
            order_by.push(identifier(name)?);
        }
    }
    if !order_by.is_empty() {
        sql.push_str(&format!(" ORDER BY {}", order_by.join(", ")));
    }
    sql.push_str(" LIMIT ? OFFSET ?");
    params.push(Value::from(input.limit + 1));
    params.push(Value::from(input.offset));
    let mut result = conn
        .exec_iter(sql, Params::Positional(params))
        .await
        .map_err(db_error)?;
    let mut rows = Vec::new();
    let mut bytes = 0;
    let mut has_more = false;
    while let Some(row) = result.next().await.map_err(db_error)? {
        if rows.len() == input.limit as usize {
            has_more = true;
            break;
        }
        let mut values = row_cells(&row, true);
        let mut row_bytes = values.iter().map(Cell::size).sum::<usize>();
        if row_bytes > MAX_PAGE_BYTES {
            for value in &mut values {
                if value.size() > 1024 {
                    let prefix = value.text().unwrap_or_default().chars().take(120).collect();
                    *value = Cell::Preview(prefix);
                }
            }
            row_bytes = values.iter().map(Cell::size).sum();
        }
        if !rows.is_empty() && bytes + row_bytes > MAX_PAGE_BYTES {
            has_more = true;
            break;
        }
        bytes += row_bytes;
        rows.push(values);
    }
    let next_offset = has_more
        .then(|| input.offset.checked_add(rows.len() as u32))
        .flatten();
    Ok(Page {
        structure,
        rows,
        next_offset,
    })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MutationInput {
    pub connection_id: String,
    pub table: TableRef,
    pub action: MutationAction,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum MutationAction {
    Insert {
        values: BTreeMap<String, Cell>,
    },
    Update {
        values: BTreeMap<String, Cell>,
        original: BTreeMap<String, Cell>,
    },
    Delete {
        original: BTreeMap<String, Cell>,
        confirmation: String,
    },
}

fn key_predicate(
    structure: &Structure,
    original: &BTreeMap<String, Cell>,
) -> Result<(String, Vec<Value>), String> {
    if structure.primary_key.is_empty() {
        return Err("La edición visual requiere una clave primaria.".into());
    }
    if original.len() != structure.columns.len()
        || structure.columns.iter().any(|column| {
            original
                .get(&column.name)
                .is_none_or(|value| matches!(value, Cell::Preview(_)))
        })
    {
        return Err("Vuelve a cargar la fila completa antes de modificarla.".into());
    }
    let mut params = Vec::new();
    let mut comparisons = Vec::new();
    for name in &structure.primary_key {
        let value = original
            .get(name)
            .ok_or("La fila no contiene su clave primaria.")?;
        if matches!(value, Cell::Null) {
            return Err("La clave primaria no puede ser nula.".into());
        }
        let (comparison, parameter) = equality(verify_column(structure, name)?, value)?;
        comparisons.push(comparison);
        params.push(parameter);
    }
    Ok((comparisons.join(" AND "), params))
}

fn equality(column: &ColumnInfo, value: &Cell) -> Result<(String, Value), String> {
    let name = identifier(&column.name)?;
    let mut rhs = "?".to_owned();
    // Strings can force integer/DECIMAL operands into f64 comparisons. Use an
    // integer parameter or an explicit server-side numeric representation.
    let parameter = match value {
        Cell::Integer(input) => Value::Int(input.parse().map_err(|_| "Valor entero inválido.")?),
        Cell::Unsigned(input) => Value::UInt(
            input
                .parse()
                .map_err(|_| "Valor entero sin signo inválido.")?,
        ),
        Cell::Float(input) => {
            let number = input
                .parse::<f64>()
                .map_err(|_| "Valor de punto flotante inválido.")?;
            if !number.is_finite() {
                return Err("Valor de punto flotante inválido.".into());
            }
            if column.data_type == "float" {
                Value::Float(number as f32)
            } else {
                Value::Double(number)
            }
        }
        Cell::Decimal(input) => {
            if input.len() > 100
                || !input
                    .bytes()
                    .all(|byte| byte.is_ascii_digit() || matches!(byte, b'+' | b'-' | b'.'))
                || !input.bytes().any(|byte| byte.is_ascii_digit())
                || input.matches('.').count() > 1
                || input
                    .bytes()
                    .skip(1)
                    .any(|byte| matches!(byte, b'+' | b'-'))
            {
                return Err("Valor decimal inválido.".into());
            }
            let precision = column
                .column_type
                .split_once('(')
                .and_then(|(_, rest)| rest.split_once(')'))
                .map(|(precision, _)| precision)
                .filter(|precision| precision.chars().all(|ch| ch.is_ascii_digit() || ch == ','))
                .ok_or("Precisión de columna decimal desconocida.")?;
            rhs = format!("CAST(? AS DECIMAL({precision}))");
            value.parameter()?
        }
        _ => value.parameter()?,
    };
    Ok((format!("{name} <=> {rhs}"), parameter))
}

fn write_values(
    structure: &Structure,
    values: BTreeMap<String, Cell>,
) -> Result<(Vec<String>, Vec<Value>), String> {
    let mut columns = Vec::new();
    let mut params = Vec::new();
    for (name, value) in values {
        let column = verify_column(structure, &name)?;
        if column.generated() || !column.nullable && matches!(value, Cell::Null) {
            return Err("No se puede escribir una columna generada o asignar NULL a una columna obligatoria.".into());
        }
        columns.push(identifier(&name)?);
        params.push(value.parameter()?);
    }
    Ok((columns, params))
}

pub(super) async fn mutate(conn: &mut Conn, input: MutationInput) -> Result<u64, String> {
    writable_database(&input.table.database)?;
    let qualified = input.table.sql()?;
    let mut transaction = conn
        .start_transaction(TxOpts::default())
        .await
        .map_err(db_error)?;
    // Acquire the same metadata lock used by writes before fetching metadata
    // so a concurrent ALTER cannot change the key or engine after inspection.
    transaction
        .query_drop(format!("SELECT 1 FROM {qualified} LIMIT 0"))
        .await
        .map_err(db_error)?;
    let structure = describe(&mut transaction, &input.table).await?;
    if !structure.editable {
        return Err("La edición visual requiere una tabla InnoDB.".into());
    }
    let (sql, parameters) = match input.action {
        MutationAction::Insert { values } => {
            let (names, params) = write_values(&structure, values)?;
            (insert_sql(&qualified, &names), params)
        }
        action => {
            let original = match &action {
                MutationAction::Update { original, .. }
                | MutationAction::Delete { original, .. } => original,
                MutationAction::Insert { .. } => unreachable!(),
            };
            let (predicate, key) = key_predicate(&structure, original)?;
            let sql = format!(
                "SELECT {} FROM {qualified} WHERE {predicate} LIMIT 2 FOR UPDATE",
                column_list(&structure.columns)?
            );
            let rows: Vec<Row> = transaction
                .exec(sql, Params::Positional(key.clone()))
                .await
                .map_err(db_error)?;
            let unchanged = rows.len() == 1
                && structure
                    .columns
                    .iter()
                    .zip(row_cells(&rows[0], false))
                    .all(|(column, cell)| original.get(&column.name) == Some(&cell));
            if !unchanged {
                return Err(
                    "La fila cambió o se eliminó en otra sesión. Actualiza antes de guardar."
                        .into(),
                );
            }
            match action {
                MutationAction::Update { values, .. } => {
                    if values.is_empty() {
                        return Err("Selecciona al menos una columna para actualizar.".into());
                    }
                    let (names, mut params) = write_values(&structure, values)?;
                    let assignments = names
                        .iter()
                        .map(|name| format!("{name} = ?"))
                        .collect::<Vec<_>>()
                        .join(", ");
                    params.extend(key);
                    (
                        format!("UPDATE {qualified} SET {assignments} WHERE {predicate} LIMIT 1"),
                        params,
                    )
                }
                MutationAction::Delete { confirmation, .. } => {
                    input.table.confirmed(&confirmation)?;
                    (
                        format!("DELETE FROM {qualified} WHERE {predicate} LIMIT 1"),
                        key,
                    )
                }
                MutationAction::Insert { .. } => unreachable!(),
            }
        }
    };
    transaction
        .exec_drop(sql, Params::Positional(parameters))
        .await
        .map_err(db_error)?;
    let affected = transaction.affected_rows();
    transaction.commit().await.map_err(db_error)?;
    Ok(affected)
}

pub(super) fn insert_sql(table: &str, columns: &[String]) -> String {
    let parameters = vec!["?"; columns.len()].join(", ");
    format!(
        "INSERT INTO {table} ({}) VALUES ({parameters})",
        columns.join(", ")
    )
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DdlInput {
    pub connection_id: String,
    pub database: String,
    pub action: DdlAction,
    pub confirmation: String,
}

#[derive(Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum DdlAction {
    CreateDatabase,
    DropDatabase,
    CreateTable {
        name: String,
    },
    RenameTable {
        name: String,
        target: String,
    },
    DropTable {
        name: String,
    },
    TruncateTable {
        name: String,
    },
    AddColumn {
        name: String,
        column: String,
        data_type: BasicType,
        nullable: bool,
    },
    DropColumn {
        name: String,
        column: String,
    },
    AddIndex {
        name: String,
        index: String,
        column: String,
        unique: bool,
    },
    DropIndex {
        name: String,
        index: String,
    },
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BasicType {
    Integer,
    Bigint,
    Varchar,
    Text,
    Date,
    Datetime,
    Decimal,
    Blob,
}

impl BasicType {
    fn sql(self) -> &'static str {
        match self {
            Self::Integer => "INT",
            Self::Bigint => "BIGINT",
            Self::Varchar => "VARCHAR(255)",
            Self::Text => "TEXT",
            Self::Date => "DATE",
            Self::Datetime => "DATETIME(6)",
            Self::Decimal => "DECIMAL(38,10)",
            Self::Blob => "BLOB",
        }
    }
}

pub(super) async fn ddl(conn: &mut Conn, input: DdlInput) -> Result<(), String> {
    let database = writable_database(&input.database)?;
    let table = |name: &str| -> Result<_, String> {
        let expected = format!("{}.{}", input.database, name);
        if input.confirmation != expected {
            return Err("Escribe el nombre completo de la tabla de destino.".into());
        }
        Ok(format!("{database}.{}", identifier(name)?))
    };
    let sql = match input.action {
        DdlAction::CreateDatabase | DdlAction::DropDatabase => {
            if input.confirmation != input.database { return Err("Escribe el nombre de la base de datos de destino.".into()); }
            if matches!(input.action, DdlAction::CreateDatabase) {
                format!("CREATE DATABASE {database} CHARACTER SET utf8mb4")
            } else {
                format!("DROP DATABASE {database}")
            }
        }
        DdlAction::CreateTable { name } => format!("CREATE TABLE {} (id BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY) ENGINE=InnoDB", table(&name)?),
        DdlAction::RenameTable { name, target } => format!("RENAME TABLE {} TO {database}.{}", table(&name)?, identifier(&target)?),
        DdlAction::DropTable { name } => format!("DROP TABLE {}", table(&name)?),
        DdlAction::TruncateTable { name } => format!("TRUNCATE TABLE {}", table(&name)?),
        DdlAction::AddColumn { name, column, data_type, nullable } => format!("ALTER TABLE {} ADD COLUMN {} {} {}", table(&name)?, identifier(&column)?, data_type.sql(), if nullable { "NULL" } else { "NOT NULL" }),
        DdlAction::DropColumn { name, column } => format!("ALTER TABLE {} DROP COLUMN {}", table(&name)?, identifier(&column)?),
        DdlAction::AddIndex { name, index, column, unique } => format!("CREATE {}INDEX {} ON {} ({})", if unique { "UNIQUE " } else { "" }, identifier(&index)?, table(&name)?, identifier(&column)?),
        DdlAction::DropIndex { name, index } => format!("DROP INDEX {} ON {}", identifier(&index)?, table(&name)?),
    };
    conn.query_drop(sql).await.map_err(db_error)
}
