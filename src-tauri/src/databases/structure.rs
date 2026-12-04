//! Visual PostgreSQL DDL. No caller-supplied SQL expressions or type names.
use super::*;
use serde::{Deserialize, Serialize};

#[path = "constraints.rs"]
mod constraints;
pub use constraints::ConstraintDefinition;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VisualType {
    pub kind: TypeKind,
    pub length: Option<u32>,
    pub precision: Option<u16>,
    pub scale: Option<u16>,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum TypeKind {
    Smallint,
    Integer,
    Bigint,
    Text,
    Varchar,
    Numeric,
    Boolean,
    Uuid,
    Jsonb,
    Date,
    Timestamp,
    Timestamptz,
    Bytea,
    Real,
    DoublePrecision,
}
impl VisualType {
    pub fn sql(&self) -> Result<String, String> {
        let bad = || "Tipo inválido: revisa longitud, precisión y escala.".to_owned();
        match self.kind {
            TypeKind::Varchar => {
                if self.precision.is_some() || self.scale.is_some() {
                    return Err(bad());
                }
                match self.length {
                    Some(n) if (1..=10_485_760).contains(&n) => {
                        Ok(format!("pg_catalog.varchar({n})"))
                    }
                    None => Ok("pg_catalog.varchar".into()),
                    _ => Err(bad()),
                }
            }
            TypeKind::Numeric => {
                if self.length.is_some() {
                    return Err(bad());
                }
                match (self.precision, self.scale) {
                    (None, None) => Ok("pg_catalog.numeric".into()),
                    (Some(p), s) if (1..=1000).contains(&p) && s.unwrap_or(0) <= p => {
                        Ok(format!("pg_catalog.numeric({p},{})", s.unwrap_or(0)))
                    }
                    _ => Err(bad()),
                }
            }
            _ => {
                if self.length.is_some() || self.precision.is_some() || self.scale.is_some() {
                    return Err(bad());
                }
                Ok(format!(
                    "pg_catalog.{}",
                    match self.kind {
                        TypeKind::Smallint => "int2",
                        TypeKind::Integer => "int4",
                        TypeKind::Bigint => "int8",
                        TypeKind::Text => "text",
                        TypeKind::Boolean => "bool",
                        TypeKind::Uuid => "uuid",
                        TypeKind::Jsonb => "jsonb",
                        TypeKind::Date => "date",
                        TypeKind::Timestamp => "timestamp",
                        TypeKind::Timestamptz => "timestamptz",
                        TypeKind::Bytea => "bytea",
                        TypeKind::Real => "float4",
                        TypeKind::DoublePrecision => "float8",
                        _ => unreachable!(),
                    }
                ))
            }
        }
    }
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ColumnDefinition {
    pub name: String,
    pub data_type: VisualType,
    pub nullable: bool,
    pub identity: bool,
    pub primary_key: bool,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum ColumnDefault {
    Literal { value: String },
    Null,
    CurrentDate,
    CurrentTimestamp,
}
impl ColumnDefault {
    fn sql(&self) -> Result<String, String> {
        match self {
            Self::Literal { value } => {
                if value.len() > 8192 || value.contains('\0') {
                    return Err(
                        "El valor literal admite hasta 8192 bytes UTF-8 y no permite NUL.".into(),
                    );
                }
                // E-literals escape backslashes independently of standard_conforming_strings.
                Ok(format!(
                    "E'{}'",
                    value.replace('\\', "\\\\").replace('\'', "''")
                ))
            }
            Self::Null => Ok("NULL".into()),
            Self::CurrentDate => Ok("CURRENT_DATE".into()),
            Self::CurrentTimestamp => Ok("CURRENT_TIMESTAMP".into()),
        }
    }
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum StructureAction {
    AddConstraint {
        constraint: ConstraintDefinition,
    },
    ReplaceConstraint {
        name: String,
        constraint: ConstraintDefinition,
    },
    RenameConstraint {
        name: String,
        new_name: String,
    },
    ValidateConstraint {
        name: String,
    },
    DropConstraint {
        name: String,
    },
    AddColumn {
        column: ColumnDefinition,
    },
    RenameColumn {
        name: String,
        new_name: String,
    },
    SetColumnType {
        name: String,
        data_type: VisualType,
    },
    SetColumnDefault {
        name: String,
        value: ColumnDefault,
    },
    DropColumnDefault {
        name: String,
    },
    SetNullable {
        name: String,
        nullable: bool,
    },
    DropColumn {
        name: String,
    },
    CreateIndex {
        name: String,
        columns: Vec<String>,
        unique: bool,
    },
    DropIndex {
        name: String,
    },
    CreateTable {
        columns: Vec<ColumnDefinition>,
    },
    CreateSchema,
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StructureInput {
    pub connection_id: String,
    pub table: TableRef,
    pub action: StructureAction,
    pub confirmation: Option<String>,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IndexInfo {
    pub name: String,
    pub definition: String,
    pub unique: bool,
    pub primary: bool,
    pub valid: bool,
    pub constraint_backed: bool,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConstraintInfo {
    pub name: String,
    pub kind: String,
    pub definition: String,
    pub schema: String,
    pub table: String,
    pub referenced_schema: Option<String>,
    pub referenced_table: Option<String>,
    pub validated: bool,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StructureCatalog {
    pub columns: Vec<ColumnInfo>,
    pub indexes: Vec<IndexInfo>,
    pub constraints: Vec<ConstraintInfo>,
    pub editable: bool,
}

fn identifier(name: &str) -> Result<(), String> {
    if name.trim().is_empty() || name.len() > 63 || name.contains('\0') {
        return Err("Nombre inválido: usa entre 1 y 63 bytes, sin caracteres NUL.".into());
    }
    Ok(())
}
fn schema_name(name: &str) -> Result<(), String> {
    identifier(name)?;
    if name == "information_schema" || name.starts_with("pg_") {
        return Err("Los esquemas del sistema están protegidos.".into());
    }
    Ok(())
}
fn column_sql(column: &ColumnDefinition) -> Result<String, String> {
    identifier(&column.name)?;
    if column.identity
        && !matches!(
            column.data_type.kind,
            TypeKind::Smallint | TypeKind::Integer | TypeKind::Bigint
        )
    {
        return Err("IDENTITY requiere un tipo entero.".into());
    }
    if column.nullable && (column.primary_key || column.identity) {
        return Err("Una clave primaria o IDENTITY no puede admitir NULL.".into());
    }
    Ok(format!(
        "{} {}{}{}{}",
        quote_ident(&column.name),
        column.data_type.sql()?,
        if column.identity {
            " GENERATED BY DEFAULT AS IDENTITY"
        } else {
            ""
        },
        if !column.nullable { " NOT NULL" } else { "" },
        if column.primary_key {
            " PRIMARY KEY"
        } else {
            ""
        }
    ))
}
// Public to the parent so integration can test the exact generated SQL without a server.
pub(super) fn statement(input: &StructureInput) -> Result<String, String> {
    schema_name(&input.table.schema)?;
    if !matches!(input.action, StructureAction::CreateSchema) {
        identifier(&input.table.name)?;
    }
    let table = qualified(&input.table);
    match &input.action {
        StructureAction::AddConstraint { .. }
        | StructureAction::ReplaceConstraint { .. }
        | StructureAction::RenameConstraint { .. }
        | StructureAction::ValidateConstraint { .. }
        | StructureAction::DropConstraint { .. } => constraints::statement(input),
        StructureAction::CreateSchema => Ok(format!(
            "CREATE SCHEMA {}",
            quote_ident(&input.table.schema)
        )),
        StructureAction::CreateTable { columns } => {
            if columns.is_empty() || columns.len() > 128 {
                return Err("Una tabla visual requiere entre 1 y 128 columnas.".into());
            }
            let mut names = std::collections::HashSet::new();
            if columns.iter().any(|c| !names.insert(&c.name))
                || columns.iter().filter(|c| c.primary_key).count() > 1
            {
                return Err("Revisa nombres duplicados y selecciona como máximo una clave primaria; para claves compuestas usa SQL.".into());
            }
            let definitions = columns
                .iter()
                .map(column_sql)
                .collect::<Result<Vec<_>, _>>()?;
            Ok(format!("CREATE TABLE {table} ({})", definitions.join(", ")))
        }
        StructureAction::AddColumn { column } => Ok(format!(
            "ALTER TABLE {table} ADD COLUMN {}",
            column_sql(column)?
        )),
        StructureAction::RenameColumn { name, new_name } => {
            identifier(name)?;
            identifier(new_name)?;
            Ok(format!(
                "ALTER TABLE {table} RENAME COLUMN {} TO {}",
                quote_ident(name),
                quote_ident(new_name)
            ))
        }
        StructureAction::SetColumnType { name, .. }
        | StructureAction::SetColumnDefault { name, .. }
        | StructureAction::DropColumnDefault { name } => {
            identifier(name)?;
            require_confirmation(
                input,
                &format!("{}.{}.{}", input.table.schema, input.table.name, name),
            )?;
            let clause = match &input.action {
                StructureAction::SetColumnType { data_type, .. } => {
                    format!("TYPE {}", data_type.sql()?)
                }
                StructureAction::SetColumnDefault { value, .. } => {
                    format!("SET DEFAULT {}", value.sql()?)
                }
                StructureAction::DropColumnDefault { .. } => "DROP DEFAULT".into(),
                _ => unreachable!(),
            };
            Ok(format!(
                "ALTER TABLE {table} ALTER COLUMN {} {clause}",
                quote_ident(name)
            ))
        }
        StructureAction::SetNullable { name, nullable } => {
            identifier(name)?;
            require_confirmation(
                input,
                &format!("{}.{}.{}", input.table.schema, input.table.name, name),
            )?;
            Ok(format!(
                "ALTER TABLE {table} ALTER COLUMN {} {} NOT NULL",
                quote_ident(name),
                if *nullable { "DROP" } else { "SET" }
            ))
        }
        StructureAction::DropColumn { name } => {
            identifier(name)?;
            require_confirmation(
                input,
                &format!("{}.{}.{}", input.table.schema, input.table.name, name),
            )?;
            Ok(format!(
                "ALTER TABLE {table} DROP COLUMN {} RESTRICT",
                quote_ident(name)
            ))
        }
        StructureAction::CreateIndex {
            name,
            columns,
            unique,
        } => {
            identifier(name)?;
            if columns.is_empty() || columns.len() > 32 {
                return Err("Selecciona entre 1 y 32 columnas para el índice B-tree.".into());
            }
            let mut seen = std::collections::HashSet::new();
            for name in columns {
                identifier(name)?;
                if !seen.insert(name) {
                    return Err("El índice contiene columnas repetidas.".into());
                }
            }
            Ok(format!(
                "CREATE {}INDEX {} ON {table} USING btree ({})",
                if *unique { "UNIQUE " } else { "" },
                quote_ident(name),
                columns
                    .iter()
                    .map(|n| quote_ident(n))
                    .collect::<Vec<_>>()
                    .join(", ")
            ))
        }
        StructureAction::DropIndex { name } => {
            identifier(name)?;
            require_confirmation(input, &format!("{}.{}", input.table.schema, name))?;
            Ok(format!(
                "DROP INDEX {}.{} RESTRICT",
                quote_ident(&input.table.schema),
                quote_ident(name)
            ))
        }
    }
}
fn require_confirmation(input: &StructureInput, expected: &str) -> Result<(), String> {
    if input.confirmation.as_deref() != Some(expected) {
        return Err("Escribe el nombre completo del objeto para confirmar la operación.".into());
    }
    Ok(())
}

impl DatabaseState {
    pub async fn structure_catalog(
        &self,
        id: &str,
        table: TableRef,
    ) -> Result<StructureCatalog, String> {
        schema_name(&table.schema)?;
        identifier(&table.name)?;
        let session = self.session(id).await?;
        let _guard = session
            .browse_gate
            .try_lock()
            .map_err(|_| "Espera a que termine la operación actual.".to_owned())?;
        let (oid, kind) = postgres::relation(&session.client, &table).await?;
        let columns = postgres::describe(&session.client, &table).await?;
        let rows=session.client.query("SELECT ci.relname,pg_get_indexdef(i.indexrelid),i.indisunique,i.indisprimary,i.indisvalid,EXISTS(SELECT 1 FROM pg_constraint c WHERE c.conindid=i.indexrelid) FROM pg_index i JOIN pg_class ci ON ci.oid=i.indexrelid WHERE i.indrelid=$1 ORDER BY ci.relname LIMIT 2001",&[&oid]).await.map_err(db_error)?;
        if rows.len() > 2000 {
            return Err("Demasiados índices para el editor visual. Usa SQL.".into());
        }
        let indexes = rows
            .into_iter()
            .map(|r| IndexInfo {
                name: r.get(0),
                definition: r.get(1),
                unique: r.get(2),
                primary: r.get(3),
                valid: r.get(4),
                constraint_backed: r.get(5),
            })
            .collect();
        let rows=session.client.query("SELECT c.conname,c.contype::text,pg_get_constraintdef(c.oid,true),n.nspname,t.relname,rn.nspname,rt.relname,c.convalidated FROM pg_constraint c JOIN pg_class t ON t.oid=c.conrelid JOIN pg_namespace n ON n.oid=t.relnamespace LEFT JOIN pg_class rt ON rt.oid=c.confrelid LEFT JOIN pg_namespace rn ON rn.oid=rt.relnamespace WHERE c.conrelid=$1 OR c.confrelid=$1 ORDER BY n.nspname,t.relname,c.conname LIMIT 2001",&[&oid]).await.map_err(db_error)?;
        if rows.len() > 2000 {
            return Err("Demasiadas restricciones para el editor visual. Usa SQL.".into());
        }
        let constraints = rows
            .into_iter()
            .map(|r| ConstraintInfo {
                name: r.get(0),
                kind: r.get(1),
                definition: r.get(2),
                schema: r.get(3),
                table: r.get(4),
                referenced_schema: r.get(5),
                referenced_table: r.get(6),
                validated: r.get(7),
            })
            .collect();
        // Ownership is ultimately enforced by PostgreSQL for each DDL command.
        let owner=session.client.query_one("SELECT pg_has_role(relowner,'USAGE') OR (SELECT rolsuper FROM pg_roles WHERE rolname=current_user) FROM pg_class WHERE oid=$1",&[&oid]).await.map_err(db_error)?.get::<_,bool>(0);
        Ok(StructureCatalog {
            columns,
            indexes,
            constraints,
            editable: kind == "r" && owner,
        })
    }
    pub async fn structure_operation(&self, input: StructureInput) -> Result<(), String> {
        let sql = statement(&input)?;
        let session = self.session(&input.connection_id).await?;
        let _guard = session
            .browse_gate
            .try_lock()
            .map_err(|_| "Espera a que termine la operación actual.".to_owned())?;
        session
            .client
            .batch_execute("BEGIN")
            .await
            .map_err(db_error)?;
        let result=async {
            if !matches!(input.action,StructureAction::CreateSchema|StructureAction::CreateTable{..}) {
                let (expected_oid,kind)=postgres::relation(&session.client,&input.table).await?;
                if kind!="r" {return Err("El editor visual modifica únicamente tablas ordinarias; usa SQL para vistas o tablas particionadas.".into());}
                // Prevent a relation/index from being replaced between validation and DDL.
                session.client.batch_execute(&format!("LOCK TABLE ONLY {} IN ACCESS EXCLUSIVE MODE",qualified(&input.table))).await.map_err(db_error)?;
                let (locked_oid,locked_kind)=postgres::relation(&session.client,&input.table).await?;
                if locked_oid != expected_oid || locked_kind != "r" { return Err("La tabla cambió mientras se esperaba el bloqueo. Actualiza la estructura y vuelve a confirmar.".into()); }
                if let StructureAction::SetColumnType { name, .. } | StructureAction::SetColumnDefault { name, .. } | StructureAction::DropColumnDefault { name } = &input.action {
                    let (oid, _) = postgres::relation(&session.client, &input.table).await?;
                    let column = session.client.query_opt("SELECT attidentity<>'' OR attgenerated<>'' FROM pg_catalog.pg_attribute WHERE attrelid=$1 AND attname=$2 AND attnum>0 AND NOT attisdropped", &[&oid, name]).await.map_err(db_error)?;
                    if column.ok_or("La columna ya no existe. Actualiza la estructura.")?.get::<_, bool>(0) {
                        return Err("Las columnas IDENTITY o generadas se administran desde SQL.".into());
                    }
                }
                if let StructureAction::DropIndex{name}=&input.action {
                    let exists=session.client.query_opt("SELECT EXISTS(SELECT 1 FROM pg_constraint c WHERE c.conindid=i.indexrelid) FROM pg_index i JOIN pg_class x ON x.oid=i.indexrelid JOIN pg_class t ON t.oid=i.indrelid JOIN pg_namespace n ON n.oid=t.relnamespace WHERE n.nspname=$1 AND t.relname=$2 AND x.relname=$3",&[&input.table.schema,&input.table.name,name]).await.map_err(db_error)?;
                    if exists.ok_or("El índice ya no pertenece a esta tabla.")?.get::<_,bool>(0) {return Err("El índice respalda una restricción. Administra esa restricción desde SQL.".into());}
                }
            }
            session.client.batch_execute(&sql).await.map_err(db_error)
        }.await;
        match result {
            Ok(()) => {
                let result = session
                    .client
                    .batch_execute("COMMIT")
                    .await
                    .map_err(db_error);
                if result.is_err() {
                    let _ = session.client.batch_execute("ROLLBACK").await;
                }
                result
            }
            Err(error) => {
                let _ = session.client.batch_execute("ROLLBACK").await;
                Err(error)
            }
        }
    }
}

#[cfg(test)]
#[path = "structure_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "constraint_tests.rs"]
mod constraint_tests;
