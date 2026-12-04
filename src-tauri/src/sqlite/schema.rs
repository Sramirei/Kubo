use std::collections::{BTreeMap, HashSet};

use rusqlite::{params_from_iter, types::Value, Connection, TransactionBehavior};
use serde::{Deserialize, Serialize};

use super::{
    sqlite_error,
    values::{row_bytes, row_cells, Cell, MAX_RESULT_BYTES},
    Result,
};

const MAX_OBJECTS: usize = 5_000;

#[derive(Clone, Copy, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ObjectKind {
    Table,
    View,
    Virtual,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ObjectInfo {
    pub(super) name: String,
    pub(super) kind: ObjectKind,
    without_rowid: bool,
    strict: bool,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Column {
    pub(super) name: String,
    declared_type: String,
    not_null: bool,
    default_sql: Option<String>,
    pub(super) primary_key_order: u32,
    pub(super) hidden: u32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Index {
    name: String,
    unique: bool,
    partial: bool,
    origin: String,
    columns: Vec<IndexColumn>,
    sql: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct IndexColumn {
    name: Option<String>,
    position: i64,
    descending: bool,
    collation: Option<String>,
    key: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ForeignKey {
    id: u32,
    order: u32,
    reference_table: String,
    source_column: String,
    reference_column: Option<String>,
    on_update: String,
    on_delete: String,
}

#[derive(Serialize)]
struct Trigger {
    name: String,
    sql: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Structure {
    object: ObjectInfo,
    columns: Vec<Column>,
    schema_version: u32,
    sql: Option<String>,
    indexes: Vec<Index>,
    foreign_keys: Vec<ForeignKey>,
    triggers: Vec<Trigger>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadInput {
    pub(super) id: String,
    object: String,
    offset: u32,
    limit: u32,
    filter: Option<String>,
    sort: Option<String>,
    descending: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DataPage {
    columns: Vec<Column>,
    rows: Vec<Vec<Cell>>,
    schema_version: u32,
    offset: u32,
    next_offset: Option<u32>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MutationInput {
    pub(super) id: String,
    object: String,
    schema_version: u32,
    action: Mutation,
    original: Option<Vec<Cell>>,
    #[serde(default)]
    values: BTreeMap<String, Cell>,
    confirmation: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum Mutation {
    Insert,
    Update,
    Delete,
}

pub(super) fn catalog(connection: &Connection) -> Result<Vec<ObjectInfo>> {
    let mut statement = connection.prepare(
        "SELECT name, type, wr, strict FROM pragma_table_list
         WHERE schema = 'main' AND type IN ('table', 'view', 'virtual') AND substr(name, 1, 7) <> 'sqlite_'
         ORDER BY name COLLATE NOCASE, name LIMIT ?1",
    ).map_err(sqlite_error)?;
    let objects = statement
        .query_map([MAX_OBJECTS as i64 + 1], read_object)
        .map_err(sqlite_error)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(sqlite_error)?;
    if objects.len() > MAX_OBJECTS {
        return Err(
            "El catálogo tiene más de 5.000 objetos. Consulta sqlite_schema desde el editor SQL."
                .into(),
        );
    }
    Ok(objects)
}

pub(super) fn object(connection: &Connection, name: &str) -> Result<ObjectInfo> {
    if name.is_empty() || name.len() > 65_536 || name.contains('\0') {
        return Err("El nombre del objeto SQLite no es válido.".into());
    }
    let mut statement = connection
        .prepare(
            "SELECT name, type, wr, strict FROM pragma_table_list
         WHERE schema = 'main' AND name = ?1 AND type IN ('table', 'view', 'virtual')
         AND substr(name, 1, 7) <> 'sqlite_'",
        )
        .map_err(sqlite_error)?;
    statement
        .query_row([name], read_object)
        .map_err(|error| match error {
            rusqlite::Error::QueryReturnedNoRows => {
                "El objeto SQLite ya no existe. Actualiza el catálogo.".into()
            }
            error => sqlite_error(error),
        })
}

fn read_object(row: &rusqlite::Row<'_>) -> rusqlite::Result<ObjectInfo> {
    let kind = match row.get_ref(1)?.as_str()? {
        "view" => ObjectKind::View,
        "virtual" => ObjectKind::Virtual,
        _ => ObjectKind::Table,
    };
    Ok(ObjectInfo {
        name: row.get(0)?,
        kind,
        without_rowid: row.get(2)?,
        strict: row.get(3)?,
    })
}

pub(super) fn columns(connection: &Connection, object: &ObjectInfo) -> Result<Vec<Column>> {
    let mut statement = connection.prepare(
        "SELECT name, type, [notnull], dflt_value, pk, hidden FROM pragma_table_xinfo(?1, 'main') ORDER BY cid",
    ).map_err(sqlite_error)?;
    let columns = statement
        .query_map([&object.name], |row| {
            Ok(Column {
                name: row.get(0)?,
                declared_type: row.get(1)?,
                not_null: row.get(2)?,
                default_sql: row.get(3)?,
                primary_key_order: row.get(4)?,
                hidden: row.get(5)?,
            })
        })
        .map_err(sqlite_error)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(sqlite_error)?;
    Ok(columns)
}

pub(super) fn describe(connection: &Connection, name: &str) -> Result<Structure> {
    let object = object(connection, name)?;
    let columns = columns(connection, &object)?;
    let schema_version = schema_version(connection)?;
    let sql = object_sql(connection, name)?;
    let indexes = indexes(connection, name)?;
    let mut statement = connection
        .prepare(
            "SELECT id, seq, [table], [from], [to], on_update, on_delete
         FROM pragma_foreign_key_list(?1, 'main') ORDER BY id, seq",
        )
        .map_err(sqlite_error)?;
    let foreign_keys = statement
        .query_map([name], |row| {
            Ok(ForeignKey {
                id: row.get(0)?,
                order: row.get(1)?,
                reference_table: row.get(2)?,
                source_column: row.get(3)?,
                reference_column: row.get(4)?,
                on_update: row.get(5)?,
                on_delete: row.get(6)?,
            })
        })
        .map_err(sqlite_error)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(sqlite_error)?;
    let mut statement = connection.prepare(
        "SELECT name, sql FROM main.sqlite_schema WHERE type = 'trigger' AND tbl_name = ?1 ORDER BY name",
    ).map_err(sqlite_error)?;
    let triggers = statement
        .query_map([name], |row| {
            Ok(Trigger {
                name: row.get(0)?,
                sql: row.get(1)?,
            })
        })
        .map_err(sqlite_error)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(sqlite_error)?;
    Ok(Structure {
        object,
        columns,
        schema_version,
        sql,
        indexes,
        foreign_keys,
        triggers,
    })
}

fn indexes(connection: &Connection, name: &str) -> Result<Vec<Index>> {
    let mut statement = connection.prepare(
        "SELECT name, [unique], partial, origin FROM pragma_index_list(?1, 'main') ORDER BY name",
    ).map_err(sqlite_error)?;
    let mut cursor = statement.query([name]).map_err(sqlite_error)?;
    let mut indexes = Vec::new();
    while let Some(row) = cursor.next().map_err(sqlite_error)? {
        let name: String = row.get(0).map_err(sqlite_error)?;
        let mut index_columns = connection.prepare(
            "SELECT name, cid, [desc], coll, [key] FROM pragma_index_xinfo(?1, 'main') ORDER BY seqno",
        ).map_err(sqlite_error)?;
        let columns = index_columns
            .query_map([&name], |row| {
                Ok(IndexColumn {
                    name: row.get(0)?,
                    position: row.get(1)?,
                    descending: row.get(2)?,
                    collation: row.get(3)?,
                    key: row.get(4)?,
                })
            })
            .map_err(sqlite_error)?
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(sqlite_error)?;
        indexes.push(Index {
            sql: object_sql(connection, &name)?,
            name,
            unique: row.get(1).map_err(sqlite_error)?,
            partial: row.get(2).map_err(sqlite_error)?,
            origin: row.get(3).map_err(sqlite_error)?,
            columns,
        });
    }
    Ok(indexes)
}

fn object_sql(connection: &Connection, name: &str) -> Result<Option<String>> {
    use rusqlite::OptionalExtension;
    connection
        .query_row(
            "SELECT sql FROM main.sqlite_schema WHERE name = ?1",
            [name],
            |row| row.get(0),
        )
        .optional()
        .map(Option::flatten)
        .map_err(sqlite_error)
}

fn schema_version(connection: &Connection) -> Result<u32> {
    // SQLite's schema cookie is signed on the SQL side, and may wrap.
    connection
        .pragma_query_value(Some("main"), "schema_version", |row| row.get::<_, i32>(0))
        .map(|version| version as u32)
        .map_err(sqlite_error)
}

pub(super) fn read(connection: &Connection, input: ReadInput) -> Result<DataPage> {
    if !(1..=100).contains(&input.limit)
        || input
            .filter
            .as_ref()
            .is_some_and(|value| value.len() > 1_024)
    {
        return Err("Usa entre 1 y 100 filas por página y un filtro de hasta 1.024 bytes.".into());
    }
    let transaction = connection.unchecked_transaction().map_err(sqlite_error)?;
    let object = object(&transaction, &input.object)?;
    let columns: Vec<_> = columns(&transaction, &object)?
        .into_iter()
        .filter(|column| column.hidden != 1)
        .collect();
    let schema_version = schema_version(&transaction)?;
    let list = select_columns(&columns);
    let source = qualified(&object.name);
    let search = input.filter.filter(|value| !value.is_empty());
    let predicate = if search.is_some() {
        let clauses = columns
            .iter()
            .map(|column| {
                format!(
                    "instr(lower(CAST({} AS TEXT)), lower(?3)) > 0",
                    quote(&column.name)
                )
            })
            .collect::<Vec<_>>()
            .join(" OR ");
        format!(" WHERE {clauses}")
    } else {
        String::new()
    };
    let order = order_for(&object, &columns, input.sort.as_deref(), input.descending)?;
    let sql = format!("SELECT {list} FROM {source}{predicate} ORDER BY {order} LIMIT ?1 OFFSET ?2");
    let mut statement = transaction.prepare(&sql).map_err(sqlite_error)?;
    let mut args = vec![
        Value::Integer(i64::from(input.limit) + 1),
        Value::Integer(i64::from(input.offset)),
    ];
    if let Some(search) = search {
        args.push(Value::Text(search));
    }
    let mut cursor = statement
        .query(params_from_iter(args))
        .map_err(sqlite_error)?;
    let mut next_offset = None;
    let mut bytes = 0usize;
    let mut rows = Vec::new();
    while let Some(row) = cursor.next().map_err(sqlite_error)? {
        let next = input
            .offset
            .checked_add(rows.len() as u32)
            .ok_or("La página supera el límite de desplazamiento.")?;
        if rows.len() == input.limit as usize {
            next_offset = Some(next);
            break;
        }
        let cells = match row_cells(row, columns.len()) {
            Ok(cells) => cells,
            Err(error) if rows.is_empty() => return Err(error),
            Err(_) => {
                next_offset = Some(next);
                break;
            }
        };
        bytes += row_bytes(&cells)?;
        if bytes > MAX_RESULT_BYTES {
            if rows.is_empty() {
                return Err(
                    "La fila supera 2 MiB. Consulta columnas individuales desde el editor SQL."
                        .into(),
                );
            }
            next_offset = Some(next);
            break;
        }
        rows.push(cells);
    }
    Ok(DataPage {
        columns,
        rows,
        schema_version,
        offset: input.offset,
        next_offset,
    })
}

pub(super) fn mutate(connection: &mut Connection, input: MutationInput) -> Result<u64> {
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(sqlite_error)?;
    if schema_version(&transaction)? != input.schema_version {
        return Err("La estructura cambió. Actualiza las filas antes de guardar.".into());
    }
    let object = object(&transaction, &input.object)?;
    if object.kind != ObjectKind::Table {
        return Err("La edición visual requiere una tabla SQLite ordinaria.".into());
    }
    let columns: Vec<_> = columns(&transaction, &object)?
        .into_iter()
        .filter(|column| column.hidden != 1)
        .collect();
    let target = qualified(&object.name);
    let changed = match input.action {
        Mutation::Insert => insert(
            &transaction,
            &object,
            &columns,
            input
                .values
                .iter()
                .map(|(name, cell)| (name.as_str(), cell)),
        )?,
        Mutation::Update | Mutation::Delete => {
            let original = input
                .original
                .ok_or("La edición requiere la fila original.")?;
            let keys = checked_keys(&columns, &original)?;
            let bindings: Vec<_> = keys
                .iter()
                .enumerate()
                .map(|(index, (_, cell))| cell.bind(index + 1))
                .collect::<Result<_>>()?;
            let predicate = keys
                .iter()
                .zip(&bindings)
                .map(|((column, _), (parameter, _))| {
                    format!("{} = {parameter}", quote(&column.name))
                })
                .collect::<Vec<_>>()
                .join(" AND ");
            let list = select_columns(&columns);
            {
                let mut statement = transaction
                    .prepare(&format!(
                        "SELECT {list} FROM {target} WHERE {predicate} LIMIT 2"
                    ))
                    .map_err(sqlite_error)?;
                let mut cursor = statement
                    .query(params_from_iter(bindings.iter().map(|(_, value)| value)))
                    .map_err(sqlite_error)?;
                let current = cursor.next().map_err(sqlite_error)?.ok_or(conflict())?;
                if row_cells(current, columns.len())? != original
                    || cursor.next().map_err(sqlite_error)?.is_some()
                {
                    return Err(conflict().into());
                }
            }
            let mut params: Vec<_> = bindings.into_iter().map(|(_, value)| value).collect();
            match input.action {
                Mutation::Update => {
                    if input.values.is_empty() {
                        return Err("Edita al menos un valor antes de guardar.".into());
                    }
                    let mut assignments = Vec::new();
                    for (name, cell) in &input.values {
                        check_editable(&columns, name)?;
                        let (parameter, value) = cell.bind(params.len() + 1)?;
                        params.push(value);
                        assignments.push(format!("{} = {parameter}", quote(name)));
                    }
                    transaction
                        .execute(
                            &format!(
                                "UPDATE {target} SET {} WHERE {predicate}",
                                assignments.join(", ")
                            ),
                            params_from_iter(params),
                        )
                        .map_err(sqlite_error)?
                }
                Mutation::Delete => {
                    if input.confirmation.as_deref() != Some(object.name.as_str()) {
                        return Err(
                            "Confirma la tabla de destino antes de eliminar el registro.".into(),
                        );
                    }
                    transaction
                        .execute(
                            &format!("DELETE FROM {target} WHERE {predicate}"),
                            params_from_iter(params),
                        )
                        .map_err(sqlite_error)?
                }
                Mutation::Insert => unreachable!(),
            }
        }
    };
    if changed != 1 {
        return Err("SQLite no confirmó exactamente un registro. Se revirtió la operación.".into());
    }
    transaction.commit().map_err(sqlite_error)?;
    Ok(changed as u64)
}

fn checked_keys<'a>(columns: &'a [Column], row: &'a [Cell]) -> Result<Vec<(&'a Column, &'a Cell)>> {
    if columns.len() != row.len() {
        return Err("La estructura de la fila cambió. Actualiza la página.".into());
    }
    let mut keys: Vec<_> = columns
        .iter()
        .zip(row)
        .filter(|(column, _)| column.primary_key_order > 0)
        .collect();
    if keys.is_empty() || keys.iter().any(|(_, value)| **value == Cell::Null) {
        return Err("Editar o eliminar requiere una clave primaria completa y no nula.".into());
    }
    keys.sort_by_key(|(column, _)| column.primary_key_order);
    Ok(keys)
}

fn conflict() -> &'static str {
    "La fila cambió o ya no existe. Actualiza la página antes de guardar."
}

pub(super) fn insert<'a>(
    connection: &Connection,
    object: &ObjectInfo,
    columns: &[Column],
    fields: impl IntoIterator<Item = (&'a str, &'a Cell)>,
) -> Result<usize> {
    let target = qualified(&object.name);
    let mut names = Vec::new();
    let mut placeholders = Vec::new();
    let mut values = Vec::new();
    for (name, cell) in fields {
        check_editable(columns, name)?;
        let (parameter, value) = cell.bind(values.len() + 1)?;
        names.push(quote(name));
        placeholders.push(parameter);
        values.push(value);
    }
    if names.is_empty() {
        return connection
            .execute(&format!("INSERT INTO {target} DEFAULT VALUES"), [])
            .map_err(sqlite_error);
    }
    let sql = format!(
        "INSERT INTO {target} ({}) VALUES ({})",
        names.join(", "),
        placeholders.join(", ")
    );
    let mut statement = connection.prepare_cached(&sql).map_err(sqlite_error)?;
    statement
        .execute(params_from_iter(values))
        .map_err(sqlite_error)
}

pub(super) fn check_editable(columns: &[Column], name: &str) -> Result<()> {
    if columns
        .iter()
        .any(|column| column.name == name && column.hidden == 0)
    {
        Ok(())
    } else {
        Err("Una columna no existe o es calculada. Actualiza la estructura.".into())
    }
}

fn order_for(
    object: &ObjectInfo,
    columns: &[Column],
    sort: Option<&str>,
    descending: bool,
) -> Result<String> {
    let mut order = Vec::new();
    let mut used = HashSet::new();
    if let Some(sort) = sort {
        if !columns.iter().any(|column| column.name == sort) {
            return Err("La columna de ordenación ya no existe.".into());
        }
        let direction = if descending { "DESC" } else { "ASC" };
        order.push(format!("{} COLLATE BINARY {direction}", quote(sort)));
        used.insert(sort);
    }
    let mut keys: Vec<_> = columns
        .iter()
        .filter(|column| column.primary_key_order > 0)
        .collect();
    keys.sort_by_key(|column| column.primary_key_order);
    for key in keys {
        if used.insert(&key.name) {
            order.push(format!("{} COLLATE BINARY", quote(&key.name)));
        }
    }
    let rowid = ["rowid", "_rowid_", "oid"].into_iter().find(|alias| {
        columns
            .iter()
            .all(|column| !column.name.eq_ignore_ascii_case(alias))
    });
    if let Some(rowid) = rowid.filter(|_| object.kind == ObjectKind::Table && !object.without_rowid)
    {
        order.push(quote(rowid));
    } else {
        for column in columns {
            if used.insert(&column.name) {
                order.push(format!("{} COLLATE BINARY", quote(&column.name)));
            }
        }
    }
    if order.is_empty() {
        return Err("El objeto SQLite no tiene columnas visibles.".into());
    }
    Ok(order.join(", "))
}

pub(super) fn select_columns(columns: &[Column]) -> String {
    columns
        .iter()
        .map(|column| quote(&column.name))
        .collect::<Vec<_>>()
        .join(", ")
}

pub(super) fn qualified(name: &str) -> String {
    format!("main.{}", quote(name))
}

pub(super) fn quote(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}
