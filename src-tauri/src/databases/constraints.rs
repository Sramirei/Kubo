use super::*;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ReferentialAction {
    NoAction,
    Restrict,
    Cascade,
    SetNull,
    SetDefault,
}
impl ReferentialAction {
    fn sql(&self) -> &'static str {
        match self {
            Self::NoAction => "NO ACTION",
            Self::Restrict => "RESTRICT",
            Self::Cascade => "CASCADE",
            Self::SetNull => "SET NULL",
            Self::SetDefault => "SET DEFAULT",
        }
    }
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum CheckOperator {
    Equal,
    NotEqual,
    Greater,
    GreaterOrEqual,
    Less,
    LessOrEqual,
    IsNull,
    IsNotNull,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum ConstraintDefinition {
    PrimaryKey {
        name: String,
        columns: Vec<String>,
    },
    Unique {
        name: String,
        columns: Vec<String>,
    },
    Check {
        name: String,
        column: String,
        operator: CheckOperator,
        value: Option<String>,
    },
    ForeignKey {
        name: String,
        columns: Vec<String>,
        referenced_table: TableRef,
        referenced_columns: Vec<String>,
        on_delete: ReferentialAction,
        on_update: ReferentialAction,
    },
}
impl ConstraintDefinition {
    fn name(&self) -> &str {
        match self {
            Self::PrimaryKey { name, .. }
            | Self::Unique { name, .. }
            | Self::Check { name, .. }
            | Self::ForeignKey { name, .. } => name,
        }
    }
    fn clause(&self) -> Result<String, String> {
        identifier(self.name())?;
        let definition = match self {
            Self::PrimaryKey { columns, .. } => format!("PRIMARY KEY ({})", column_list(columns)?),
            Self::Unique { columns, .. } => format!("UNIQUE ({})", column_list(columns)?),
            Self::Check {
                column,
                operator,
                value,
                ..
            } => {
                identifier(column)?;
                let column = quote_ident(column);
                let expression = match operator {
                    CheckOperator::IsNull | CheckOperator::IsNotNull => {
                        if value.is_some() {
                            return Err(
                                "La comprobación de NULL no admite un valor literal.".into()
                            );
                        }
                        format!(
                            "{column} IS {}NULL",
                            if matches!(operator, CheckOperator::IsNotNull) {
                                "NOT "
                            } else {
                                ""
                            }
                        )
                    }
                    _ => {
                        let value = value
                            .clone()
                            .ok_or("Falta el valor literal de la comprobación.")?;
                        let literal = ColumnDefault::Literal { value }.sql()?;
                        let op = match operator {
                            CheckOperator::Equal => "=",
                            CheckOperator::NotEqual => "<>",
                            CheckOperator::Greater => ">",
                            CheckOperator::GreaterOrEqual => ">=",
                            CheckOperator::Less => "<",
                            CheckOperator::LessOrEqual => "<=",
                            _ => unreachable!(),
                        };
                        format!("{column} {op} {literal}")
                    }
                };
                format!("CHECK ({expression})")
            }
            Self::ForeignKey {
                columns,
                referenced_table,
                referenced_columns,
                on_delete,
                on_update,
                ..
            } => {
                schema_name(&referenced_table.schema)?;
                identifier(&referenced_table.name)?;
                if columns.len() != referenced_columns.len() {
                    return Err(
                        "La relación requiere igual cantidad de columnas de origen y destino."
                            .into(),
                    );
                }
                format!(
                    "FOREIGN KEY ({}) REFERENCES {} ({}) ON DELETE {} ON UPDATE {}",
                    column_list(columns)?,
                    qualified(referenced_table),
                    column_list(referenced_columns)?,
                    on_delete.sql(),
                    on_update.sql()
                )
            }
        };
        Ok(format!(
            "ADD CONSTRAINT {} {definition}",
            quote_ident(self.name())
        ))
    }
}
fn column_list(columns: &[String]) -> Result<String, String> {
    if columns.is_empty() || columns.len() > 32 {
        return Err("Selecciona entre 1 y 32 columnas.".into());
    }
    let mut seen = std::collections::HashSet::new();
    for column in columns {
        identifier(column)?;
        if !seen.insert(column) {
            return Err("Las columnas de la restricción no pueden repetirse.".into());
        }
    }
    Ok(columns
        .iter()
        .map(|c| quote_ident(c))
        .collect::<Vec<_>>()
        .join(", "))
}
pub(super) fn statement(input: &StructureInput) -> Result<String, String> {
    let (name, clause) = match &input.action {
        StructureAction::AddConstraint { constraint } => (constraint.name(), constraint.clause()?),
        StructureAction::ReplaceConstraint { name, constraint } => {
            identifier(name)?;
            let table = qualified(&input.table);
            (
                name.as_str(),
                format!(
                    "DROP CONSTRAINT {} RESTRICT; ALTER TABLE ONLY {table} {}",
                    quote_ident(name),
                    constraint.clause()?
                ),
            )
        }
        StructureAction::DropConstraint { name } => {
            identifier(name)?;
            (
                name.as_str(),
                format!("DROP CONSTRAINT {} RESTRICT", quote_ident(name)),
            )
        }
        StructureAction::RenameConstraint { name, new_name } => {
            identifier(name)?;
            identifier(new_name)?;
            (
                name.as_str(),
                format!(
                    "RENAME CONSTRAINT {} TO {}",
                    quote_ident(name),
                    quote_ident(new_name)
                ),
            )
        }
        StructureAction::ValidateConstraint { name } => {
            identifier(name)?;
            (
                name.as_str(),
                format!("VALIDATE CONSTRAINT {}", quote_ident(name)),
            )
        }
        _ => return Err("Acción de restricción inválida.".into()),
    };
    require_confirmation(input, &confirmation_name(&input.table, name))?;
    Ok(format!(
        "ALTER TABLE ONLY {} {clause}",
        qualified(&input.table)
    ))
}

fn confirmation_name(table: &TableRef, name: &str) -> String {
    fn component(value: &str) -> String {
        let mut chars = value.chars();
        let plain = chars
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
            && chars.all(|c| c.is_ascii_alphanumeric() || c == '_');
        if plain {
            value.to_owned()
        } else {
            quote_ident(value)
        }
    }
    [
        component(&table.schema),
        component(&table.name),
        component(name),
    ]
    .join(".")
}
