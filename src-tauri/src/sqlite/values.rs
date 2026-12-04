use std::fmt::Write;

use rusqlite::types::{Value, ValueRef};
use serde::{Deserialize, Serialize};

use super::Result;

pub(super) const MAX_RESULT_BYTES: usize = 2 * 1024 * 1024;
const MAX_CELL_BYTES: usize = 1024 * 1024;

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(tag = "kind", content = "value", rename_all = "camelCase")]
pub enum Cell {
    Null,
    Integer(String),
    Real(String),
    Text(String),
    Blob(String),
    TextBytes(String),
}

impl Cell {
    pub(super) fn from_value(value: ValueRef<'_>) -> Result<Self> {
        match value {
            ValueRef::Null => Ok(Self::Null),
            ValueRef::Integer(value) => Ok(Self::Integer(value.to_string())),
            ValueRef::Real(value) => Ok(Self::Real(value.to_string())),
            ValueRef::Text(value) if value.len() <= MAX_CELL_BYTES => {
                match std::str::from_utf8(value) {
                    Ok(value) => Ok(Self::Text(value.into())),
                    Err(_) => Ok(Self::TextBytes(encode_hex(value))),
                }
            }
            ValueRef::Blob(value) if value.len() <= MAX_CELL_BYTES => {
                Ok(Self::Blob(encode_hex(value)))
            }
            _ => Err(
                "Una celda supera 1 MiB. Usa el editor SQL para consultar una porción del valor."
                    .into(),
            ),
        }
    }

    pub(super) fn bind(&self, index: usize) -> Result<(String, Value)> {
        let parameter = format!("?{index}");
        let value = match self {
            Self::Null => Value::Null,
            Self::Integer(value) => Value::Integer(value.parse().map_err(|_| {
                "El valor entero debe estar dentro del rango con signo de 64 bits."
            })?),
            Self::Real(value) => {
                let parsed: f64 = value
                    .parse()
                    .map_err(|_| "Introduce un valor real de SQLite.")?;
                if parsed.is_nan() {
                    return Err("SQLite no puede guardar un valor real NaN.".into());
                }
                Value::Real(parsed)
            }
            Self::Text(value) if value.len() <= MAX_CELL_BYTES => Value::Text(value.clone()),
            Self::Text(_) => return Err("El texto supera 1 MiB.".into()),
            Self::Blob(value) => Value::Blob(decode_hex(value)?),
            Self::TextBytes(value) => {
                return Ok((
                    format!("CAST({parameter} AS TEXT)"),
                    Value::Blob(decode_hex(value)?),
                ));
            }
        };
        Ok((parameter, value))
    }
}

pub(super) fn row_cells(row: &rusqlite::Row<'_>, columns: usize) -> Result<Vec<Cell>> {
    (0..columns)
        .map(|column| Cell::from_value(row.get_ref(column).map_err(super::sqlite_error)?))
        .collect()
}

pub(super) fn row_bytes(cells: &[Cell]) -> Result<usize> {
    serde_json::to_vec(cells)
        .map(|row| row.len())
        .map_err(|_| "No se pudo preparar la fila para mostrarla.".into())
}

fn encode_hex(bytes: &[u8]) -> String {
    let mut encoded = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(encoded, "{byte:02x}");
    }
    encoded
}

fn decode_hex(hex: &str) -> Result<Vec<u8>> {
    if hex.len() > MAX_CELL_BYTES * 2 {
        return Err("El valor binario supera 1 MiB.".into());
    }
    let (pairs, remainder) = hex.as_bytes().as_chunks::<2>();
    if !remainder.is_empty() {
        return Err("Introduce pares de dígitos hexadecimales.".into());
    }
    pairs
        .iter()
        .map(|pair| {
            let high = char::from(pair[0]).to_digit(16);
            let low = char::from(pair[1]).to_digit(16);
            match (high, low) {
                (Some(high), Some(low)) => Ok((high * 16 + low) as u8),
                _ => Err("Introduce pares de dígitos hexadecimales.".into()),
            }
        })
        .collect()
}
