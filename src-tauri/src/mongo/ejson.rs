use mongodb::bson::{doc, Bson, Document, JavaScriptCodeWithScope};
use serde::de::{Error, MapAccess, SeqAccess, Visitor};
use serde::ser::{SerializeMap, SerializeSeq};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;

const WRAPPERS: &[&str] = &[
    "$binary",
    "$code",
    "$date",
    "$dbPointer",
    "$maxKey",
    "$minKey",
    "$numberDecimal",
    "$numberDouble",
    "$numberInt",
    "$numberLong",
    "$oid",
    "$regularExpression",
    "$symbol",
    "$timestamp",
    "$undefined",
    "$uuid",
];

struct Ordered(Bson);

impl<'de> Deserialize<'de> for Ordered {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(OrderedVisitor).map(Self)
    }
}

struct OrderedVisitor;

impl<'de> Visitor<'de> for OrderedVisitor {
    type Value = Bson;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Extended JSON")
    }

    fn visit_bool<E: Error>(self, value: bool) -> Result<Bson, E> {
        Ok(Bson::Boolean(value))
    }

    fn visit_i64<E: Error>(self, value: i64) -> Result<Bson, E> {
        Ok(i32::try_from(value).map_or(Bson::Int64(value), Bson::Int32))
    }

    fn visit_u64<E: Error>(self, value: u64) -> Result<Bson, E> {
        self.visit_i64(i64::try_from(value).map_err(E::custom)?)
    }

    fn visit_f64<E: Error>(self, value: f64) -> Result<Bson, E> {
        Ok(Bson::Double(value))
    }

    fn visit_str<E: Error>(self, value: &str) -> Result<Bson, E> {
        Ok(Bson::String(value.into()))
    }

    fn visit_unit<E: Error>(self) -> Result<Bson, E> {
        Ok(Bson::Null)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Bson, A::Error> {
        let mut values = Vec::new();
        while let Some(Ordered(value)) = seq.next_element()? {
            values.push(value);
        }
        Ok(Bson::Array(values))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Bson, A::Error> {
        let mut document = Document::new();
        while let Some((key, Ordered(value))) = map.next_entry::<String, Ordered>()? {
            if key.contains('\0') || document.insert(key, value).is_some() {
                return Err(A::Error::custom("invalid or repeated key"));
            }
        }
        if document.len() == 2 && document.contains_key("$code") && document.contains_key("$scope")
        {
            return Ok(Bson::JavaScriptCodeWithScope(JavaScriptCodeWithScope {
                code: document.get_str("$code").map_err(A::Error::custom)?.into(),
                scope: document
                    .get_document("$scope")
                    .map_err(A::Error::custom)?
                    .clone(),
            }));
        }
        // $date's inner $numberLong is decoded first, then recreated by Extended JSON serialization.
        if document.len() == 1 && document.keys().any(|key| WRAPPERS.contains(&key.as_str())) {
            return Bson::try_from(Bson::Document(document).into_relaxed_extjson())
                .map_err(A::Error::custom);
        }
        Ok(Bson::Document(document))
    }
}

struct Canonical<'a>(&'a Bson);

impl Serialize for Canonical<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self.0 {
            Bson::Document(document) => {
                let mut map = serializer.serialize_map(Some(document.len()))?;
                for (key, value) in document {
                    map.serialize_entry(key, &Canonical(value))?;
                }
                map.end()
            }
            Bson::Array(values) => {
                let mut seq = serializer.serialize_seq(Some(values.len()))?;
                for value in values {
                    seq.serialize_element(&Canonical(value))?;
                }
                seq.end()
            }
            Bson::JavaScriptCodeWithScope(value) => {
                let mut map = serializer.serialize_map(Some(2))?;
                map.serialize_entry("$code", &value.code)?;
                map.serialize_entry("$scope", &Canonical(&Bson::Document(value.scope.clone())))?;
                map.end()
            }
            Bson::Double(value) if value.is_finite() => {
                let mut map = serializer.serialize_map(Some(1))?;
                map.serialize_entry("$numberDouble", &format!("{value:e}"))?;
                map.end()
            }
            scalar => scalar
                .clone()
                .into_canonical_extjson()
                .serialize(serializer),
        }
    }
}

pub(super) fn encode(document: Document) -> Result<String, String> {
    serde_json::to_string(&Canonical(&Bson::Document(document)))
        .map_err(|_| "No se pudo representar el documento en Extended JSON.".into())
}

pub(super) fn parse(text: &str) -> Result<Bson, String> {
    // Guard the original token boundaries and avoid coercing numbers through WebView Number.
    serde_json::from_str::<Ordered>(text)
        .map(|value| value.0)
        .map_err(|error| {
            format!(
                "Extended JSON inválido en línea {}, columna {}.",
                error.line(),
                error.column()
            )
        })
}

pub(super) fn document(text: &str) -> Result<Document, String> {
    match parse(text)? {
        Bson::Document(value) => Ok(value),
        _ => Err("Escribe un objeto Extended JSON.".into()),
    }
}

pub(super) fn bytes(document: &Document) -> Result<Vec<u8>, String> {
    let mut encoded = Vec::new();
    document
        .to_writer(&mut encoded)
        .map_err(|_| "Documento BSON inválido.".to_owned())?;
    Ok(encoded)
}

pub(super) fn document_id(document: &Document) -> Result<&Bson, String> {
    document
        .get("_id")
        .filter(|id| {
            !matches!(
                id,
                Bson::Array(_) | Bson::RegularExpression(_) | Bson::Undefined
            )
        })
        .ok_or_else(|| "El documento requiere un _id válido.".into())
}

pub(super) fn exact_id(left: &Bson, right: &Bson) -> Result<bool, String> {
    Ok(bytes(&doc! { "_id": left.clone() })? == bytes(&doc! { "_id": right.clone() })?)
}
