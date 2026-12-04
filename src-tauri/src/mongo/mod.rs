mod ejson;
mod profiles;
#[cfg(test)]
mod tests;
mod transfers;

use futures_util::TryStreamExt;
use mongodb::{
    bson::{doc, Bson, Document},
    error::{Error as MongoError, ErrorKind, WriteFailure},
    options::{ClientOptions, Collation, Credential, ServerAddress},
    results::{CollectionSpecification, CollectionType},
    Client, Collection, Cursor, IndexModel,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    future::Future,
    net::IpAddr,
    str::FromStr,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc,
    },
    time::Duration,
};
use tokio::sync::{watch, Mutex};

pub use profiles::{forget_profile, profiles, Profile};
pub use transfers::{Job, TransferInput, TransferKind};

const COMMAND_TIME: Duration = Duration::from_secs(15);
const DOCUMENT_BYTES: usize = 16 * 1024 * 1024;
const PAGE_BYTES: usize = 8 * 1024 * 1024;
const EDIT_BYTES: usize = 256 * 1024;
const INPUT_BYTES: usize = 1024 * 1024;
const MAX_OBJECTS: usize = 4096;
const CANCELLED: &str = "Operación cancelada.";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionInput {
    pub host: String,
    pub port: u16,
    pub username: Option<String>,
    pub password: Option<String>,
    pub auth_database: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionInfo {
    pub id: String,
    pub host: String,
    pub port: u16,
    pub username: Option<String>,
    pub auth_database: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Target {
    pub database: String,
    pub collection: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CollectionInfo {
    name: String,
    kind: CollectionType,
    writable: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Catalog {
    databases: Vec<String>,
    collections: Vec<CollectionInfo>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CollectionDetails {
    validator: String,
    validation_level: String,
    validation_action: String,
    indexes: Vec<IndexInfo>,
    options: String,
    writable: bool,
}

#[derive(Serialize)]
struct IndexInfo {
    name: String,
    keys: String,
    options: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FindInput {
    id: String,
    target: Target,
    operation_id: String,
    filter: String,
    projection: String,
    sort: String,
    offset: u32,
    limit: u32,
    timeout_seconds: u32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AggregateInput {
    id: String,
    target: Target,
    operation_id: String,
    pipeline: String,
    offset: u32,
    limit: u32,
    timeout_seconds: u32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResultDocument {
    json: String,
    editable: bool,
    oversized: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    documents: Vec<ResultDocument>,
    next_offset: Option<u32>,
    elapsed_ms: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MutationInput {
    id: String,
    target: Target,
    action: MutationAction,
    document: Option<String>,
    original: Option<String>,
    confirmation: Option<String>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
enum MutationAction {
    Insert,
    Duplicate,
    Replace,
    Delete,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MutationResult {
    affected: u64,
    id_json: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdminInput {
    id: String,
    target: Target,
    action: AdminAction,
    name: Option<String>,
    json: Option<String>,
    validation_level: Option<String>,
    validation_action: Option<String>,
    unique: Option<bool>,
    confirmation: Option<String>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
enum AdminAction {
    CreateCollection,
    RenameCollection,
    DropCollection,
    DropDatabase,
    SetValidator,
    CreateIndex,
    DropIndex,
}

struct Session {
    info: ConnectionInfo,
    password: Option<String>,
    client: Client,
    closing: AtomicBool,
    writes: Mutex<()>,
    operations: Mutex<HashMap<String, watch::Sender<bool>>>,
    jobs: Mutex<HashMap<String, Arc<transfers::TransferJob>>>,
}

#[derive(Default)]
pub struct State {
    serial: AtomicU64,
    connecting: Mutex<()>,
    profile_gate: Mutex<()>,
    sessions: Mutex<HashMap<String, Arc<Session>>>,
}

impl State {
    pub async fn connect(&self, input: ConnectionInput) -> Result<ConnectionInfo, String> {
        let endpoint = local_endpoint(&input.host)?;
        let _connecting = self.connecting.lock().await;
        if self.sessions.lock().await.len() >= 5 {
            return Err("Desconecta una sesión antes de abrir otra (máximo cinco).".into());
        }
        if input.port == 0 {
            return Err("El puerto debe estar entre 1 y 65535.".into());
        }
        database_name(&input.auth_database)?;
        let username = input.username.filter(|username| !username.is_empty());
        if username
            .as_ref()
            .is_some_and(|name| name.len() > 256 || name.contains('\0'))
        {
            return Err("Nombre de usuario inválido.".into());
        }
        let password = input.password.filter(|password| !password.is_empty());
        if password
            .as_ref()
            .is_some_and(|value| value.len() > 4096 || value.contains('\0'))
            || username.is_some() != password.is_some()
        {
            return Err("Completa el usuario y la contraseña, o deja ambos campos vacíos.".into());
        }
        let mut options = ClientOptions::builder()
            .hosts(vec![ServerAddress::Tcp {
                host: endpoint.clone(),
                port: Some(input.port),
            }])
            .app_name("Kubo".to_owned())
            .direct_connection(true)
            .connect_timeout(Duration::from_secs(4))
            .server_selection_timeout(Duration::from_secs(4))
            .max_pool_size(8)
            .retry_reads(false)
            .retry_writes(false)
            .build();
        options.credential = username.as_ref().map(|name| {
            Credential::builder()
                .username(name.to_owned())
                .password(password.clone().unwrap_or_default())
                .source(input.auth_database.clone())
                .build()
        });
        let client = Client::with_options(options).map_err(mongo_error)?;
        timed(Duration::from_secs(8), async {
            client
                .database(&input.auth_database)
                .run_command(doc! { "ping": 1 })
                .await
                .map_err(mongo_error)
        })
        .await?;
        let id = format!("mongo-{}", self.serial.fetch_add(1, Ordering::Relaxed));
        let info = ConnectionInfo {
            id: id.clone(),
            host: endpoint,
            port: input.port,
            username,
            auth_database: input.auth_database,
        };
        self.sessions.lock().await.insert(
            id,
            Arc::new(Session {
                info: info.clone(),
                password,
                client,
                closing: AtomicBool::default(),
                writes: Mutex::default(),
                operations: Mutex::default(),
                jobs: Mutex::default(),
            }),
        );
        Ok(info)
    }

    async fn session(&self, id: &str) -> Result<Arc<Session>, String> {
        self.sessions
            .lock()
            .await
            .get(id)
            .cloned()
            .ok_or_else(|| "La sesión MongoDB se cerró. Vuelve a conectar.".into())
    }

    pub async fn disconnect(&self, id: &str) -> Result<(), String> {
        let Some(session) = self.sessions.lock().await.get(id).cloned() else {
            return Ok(());
        };
        if session.closing.swap(true, Ordering::AcqRel) {
            return Err("MongoDB ya está cerrando la conexión.".into());
        }
        for sender in session.operations.lock().await.values() {
            let _ = sender.send(true);
        }
        let jobs: Vec<_> = session.jobs.lock().await.values().cloned().collect();
        for job in &jobs {
            job.cancel();
        }

        let finished = tokio::time::timeout(Duration::from_secs(35), async {
            let _writes = session.writes.lock().await;
            for job in jobs {
                job.finished().await;
            }
        })
        .await;
        if finished.is_err() {
            session.closing.store(false, Ordering::Release);
            return Err("MongoDB sigue terminando operaciones. Espera a que finalicen y vuelve a desconectar.".into());
        }
        self.sessions.lock().await.remove(id);
        Ok(())
    }

    pub async fn catalog(&self, id: &str, database: Option<&str>) -> Result<Catalog, String> {
        let session = self.session(id).await?;
        timed(COMMAND_TIME, async {
            match database {
                Some(name) => {
                    database_name(name)?;
                    let mut cursor = session
                        .client
                        .database(name)
                        .list_collections()
                        .await
                        .map_err(mongo_error)?;
                    let mut collections = Vec::new();
                    while let Some(spec) = cursor.try_next().await.map_err(mongo_error)? {
                        if collections.len() == MAX_OBJECTS {
                            return Err(
                                "El catálogo supera el límite de objetos que puede mostrar Kubo."
                                    .into(),
                            );
                        }
                        collections.push(CollectionInfo {
                            writable: writable(&spec) && user_database(name).is_ok(),
                            name: spec.name,
                            kind: spec.collection_type,
                        });
                    }
                    collections.sort_by(|a, b| a.name.cmp(&b.name));
                    Ok(Catalog {
                        databases: Vec::new(),
                        collections,
                    })
                }
                None => {
                    let mut databases = session
                        .client
                        .list_database_names()
                        .authorized_databases(true)
                        .await
                        .map_err(mongo_error)?;
                    databases.sort();
                    Ok(Catalog {
                        databases,
                        collections: Vec::new(),
                    })
                }
            }
        })
        .await
    }

    pub async fn describe(&self, id: &str, target: Target) -> Result<CollectionDetails, String> {
        let session = self.session(id).await?;
        timed(COMMAND_TIME, async {
            let spec = specification(&session.client, &target).await?;
            let mut indexes = Vec::new();
            if spec.collection_type != CollectionType::View {
                let mut cursor = collection(&session.client, &target)?
                    .list_indexes()
                    .await
                    .map_err(mongo_error)?;
                while let Some(index) = cursor.try_next().await.map_err(mongo_error)? {
                    let options = index.options.unwrap_or_default();
                    indexes.push(IndexInfo {
                        name: options.name.clone().unwrap_or_default(),
                        keys: ejson::encode(index.keys)?,
                        options: ejson::encode(bson_document(&options)?)?,
                    });
                }
            }
            Ok(CollectionDetails {
                validator: ejson::encode(spec.options.validator.clone().unwrap_or_default())?,
                validation_level: enum_value(spec.options.validation_level.as_ref(), "strict")?,
                validation_action: enum_value(spec.options.validation_action.as_ref(), "error")?,
                indexes,
                options: ejson::encode(bson_document(&spec.options)?)?,
                writable: writable(&spec) && user_database(&target.database).is_ok(),
            })
        })
        .await
    }

    pub async fn find(&self, input: FindInput) -> Result<Page, String> {
        let session = self.session(&input.id).await?;
        let collection = collection(&session.client, &input.target)?;
        let filter = input_doc(&input.filter)?;
        let projection = input_doc(&input.projection)?;
        let mut sort = input_doc(&input.sort)?;
        if !sort.contains_key("_id") && !sort.contains_key("$natural") {
            sort.insert("_id", 1);
        }
        let (limit, timeout) = page_limits(input.offset, input.limit, input.timeout_seconds)?;
        let projected = !projection.is_empty();
        run_operation(&session, &input.operation_id, timeout, async {
            let started = std::time::Instant::now();
            let cursor = collection
                .find(filter)
                .projection(projection)
                .sort(sort)
                .skip(u64::from(input.offset))
                .limit(i64::from(limit) + 1)
                .batch_size(limit + 1)
                .max_time(timeout)
                .await
                .map_err(mongo_error)?;
            collect_page(cursor, input.offset, limit, !projected, started).await
        })
        .await
    }

    pub async fn aggregate(&self, input: AggregateInput) -> Result<Page, String> {
        let session = self.session(&input.id).await?;
        let collection = collection(&session.client, &input.target)?;
        let mut pipeline = parse_pipeline(&input.pipeline)?;
        let (limit, timeout) = page_limits(input.offset, input.limit, input.timeout_seconds)?;
        if input.offset > 0 {
            pipeline.push(doc! { "$skip": i64::from(input.offset) });
        }
        pipeline.push(doc! { "$limit": i64::from(limit) + 1 });
        run_operation(&session, &input.operation_id, timeout, async {
            let started = std::time::Instant::now();
            let cursor = collection
                .aggregate(pipeline)
                .allow_disk_use(false)
                .max_time(timeout)
                .batch_size(limit + 1)
                .await
                .map_err(mongo_error)?;
            collect_page(cursor, input.offset, limit, false, started).await
        })
        .await
    }

    pub async fn mutate(&self, input: MutationInput) -> Result<MutationResult, String> {
        let session = self.session(&input.id).await?;
        let _write = session.writes.lock().await;
        require_open(&session)?;
        transfers::require_transfer_idle(&session).await?;
        timed(COMMAND_TIME, async {
            require_writable(&session.client, &input.target).await?;
            let collection = collection(&session.client, &input.target)?;
            if matches!(
                input.action,
                MutationAction::Insert | MutationAction::Duplicate
            ) {
                let mut value = input_doc(required(input.document.as_deref())?)?;
                if matches!(input.action, MutationAction::Duplicate) {
                    value.remove("_id");
                }
                if value.contains_key("_id") {
                    ejson::document_id(&value)?;
                }
                let result = collection.insert_one(value).await.map_err(mongo_error)?;
                return mutation_result(1, result.inserted_id);
            }
            let original = input_doc(required(input.original.as_deref())?)?;
            let id = ejson::document_id(&original)?.clone();
            let filter = compare_and_swap(&original, &id)?;
            let collation = Collation::builder().locale("simple").build();
            let affected = match input.action {
                MutationAction::Replace => {
                    let replacement = input_doc(required(input.document.as_deref())?)?;
                    if !ejson::exact_id(ejson::document_id(&replacement)?, &id)? {
                        return Err("El _id del documento es inmutable.".into());
                    }
                    let result = collection
                        .replace_one(filter, replacement)
                        .collation(collation)
                        .await
                        .map_err(mongo_error)?;
                    if result.matched_count == 0 {
                        return Err(conflict());
                    }
                    result.modified_count
                }
                MutationAction::Delete => {
                    confirm(input.confirmation.as_deref(), &namespace(&input.target))?;
                    let result = collection
                        .delete_one(filter)
                        .collation(collation)
                        .await
                        .map_err(mongo_error)?;
                    if result.deleted_count == 0 {
                        return Err(conflict());
                    }
                    result.deleted_count
                }
                MutationAction::Insert | MutationAction::Duplicate => unreachable!(),
            };
            mutation_result(affected, id)
        })
        .await
    }

    pub async fn admin(&self, input: AdminInput) -> Result<(), String> {
        let session = self.session(&input.id).await?;
        let _write = session.writes.lock().await;
        require_open(&session)?;
        transfers::require_transfer_idle(&session).await?;
        timed(COMMAND_TIME, admin_operation(&session.client, input)).await
    }

    pub async fn cancel(&self, id: &str, operation_id: &str) -> Result<(), String> {
        let session = self.session(id).await?;
        if let Some(sender) = session.operations.lock().await.get(operation_id) {
            let _ = sender.send(true);
            return Ok(());
        }
        if let Some(job) = session.jobs.lock().await.get(operation_id) {
            return if job.cancel() {
                Ok(())
            } else {
                Err("La transferencia ya se está publicando o terminó.".into())
            };
        }
        Err("La operación ya no está activa.".into())
    }
}

fn require_open(session: &Session) -> Result<(), String> {
    if session.closing.load(Ordering::Acquire) {
        Err("MongoDB está cerrando la conexión.".into())
    } else {
        Ok(())
    }
}

fn local_endpoint(host: &str) -> Result<String, String> {
    if host == "localhost" {
        // Avoid DNS or hosts configuration altering the local-only guarantee.
        return Ok("127.0.0.1".into());
    }
    IpAddr::from_str(host)
        .ok()
        .filter(IpAddr::is_loopback)
        .map(|ip| ip.to_string())
        .ok_or_else(|| "Usa localhost, una dirección 127.x.x.x o ::1.".into())
}

fn database_name(name: &str) -> Result<(), String> {
    if name.is_empty()
        || name.len() >= 64
        || name
            .chars()
            .any(|ch| ch.is_control() || ch.is_whitespace() || "/\\.\"$*<>:|?".contains(ch))
    {
        Err("Nombre de base MongoDB inválido.".into())
    } else {
        Ok(())
    }
}

fn user_database(name: &str) -> Result<(), String> {
    database_name(name)?;
    if ["admin", "config", "local"]
        .iter()
        .any(|system| name.eq_ignore_ascii_case(system))
    {
        return Err("Las bases internas se abren en modo de inspección.".into());
    }
    Ok(())
}

fn collection_name(name: &str) -> Result<(), String> {
    if name.is_empty() || name.len() > 255 || name.chars().any(|ch| ch.is_control() || ch == '$') {
        Err("Nombre de colección MongoDB inválido.".into())
    } else {
        Ok(())
    }
}

fn user_target(target: &Target) -> Result<(), String> {
    user_database(&target.database)?;
    collection_name(&target.collection)?;
    if target.collection.starts_with("system.") {
        return Err("Las colecciones internas se abren en modo de inspección.".into());
    }
    Ok(())
}

fn namespace(target: &Target) -> String {
    format!("{}.{}", target.database, target.collection)
}

fn confirm(actual: Option<&str>, required: &str) -> Result<(), String> {
    if actual == Some(required) {
        Ok(())
    } else {
        Err("Escribe el destino exacto para confirmar la operación.".into())
    }
}

fn required(value: Option<&str>) -> Result<&str, String> {
    value.ok_or_else(|| "Faltan datos obligatorios para esta operación.".into())
}

fn collection(client: &Client, target: &Target) -> Result<Collection<Document>, String> {
    database_name(&target.database)?;
    collection_name(&target.collection)?;
    Ok(client
        .database(&target.database)
        .collection(&target.collection))
}

async fn specification(
    client: &Client,
    target: &Target,
) -> Result<CollectionSpecification, String> {
    collection(client, target)?;
    client
        .database(&target.database)
        .list_collections()
        .filter(doc! { "name": &target.collection })
        .await
        .map_err(mongo_error)?
        .try_next()
        .await
        .map_err(mongo_error)?
        .ok_or_else(|| "La colección ya no existe o no está visible para esta conexión.".into())
}

fn writable(spec: &CollectionSpecification) -> bool {
    spec.collection_type == CollectionType::Collection
        && !spec.info.read_only
        && !spec.name.starts_with("system.")
        && spec.options.capped != Some(true)
}

async fn require_writable(client: &Client, target: &Target) -> Result<(), String> {
    user_target(target)?;
    if !writable(&specification(client, target).await?) {
        return Err("La colección está en modo de inspección.".into());
    }
    Ok(())
}

fn input_doc(text: &str) -> Result<Document, String> {
    if text.len() > INPUT_BYTES {
        return Err("El editor admite hasta 1 MiB por entrada. Usa archivos para transferir documentos mayores.".into());
    }
    ejson::document(text)
}

fn page_limits(offset: u32, limit: u32, seconds: u32) -> Result<(u32, Duration), String> {
    if !(1..=100).contains(&limit)
        || !(1..=120).contains(&seconds)
        || offset > i32::MAX as u32 - limit
    {
        return Err(
            "La página admite de 1 a 100 documentos y un tiempo de 1 a 120 segundos.".into(),
        );
    }
    Ok((limit, Duration::from_secs(u64::from(seconds))))
}

async fn collect_page(
    mut cursor: Cursor<Document>,
    offset: u32,
    limit: u32,
    editable: bool,
    started: std::time::Instant,
) -> Result<Page, String> {
    let mut documents = Vec::new();
    let mut size = 0;
    let mut more = false;
    while let Some(document) = cursor.try_next().await.map_err(mongo_error)? {
        if documents.len() == limit as usize {
            more = true;
            break;
        }
        let id = document.get("_id").cloned();
        let json = ejson::encode(document.clone())?;
        let editable = editable
            && json.len() <= EDIT_BYTES
            && id
                .as_ref()
                .is_some_and(|id| compare_and_swap(&document, id).is_ok())
            && ejson::document(&json)
                .and_then(|roundtrip| ejson::bytes(&roundtrip))
                .ok()
                == Some(ejson::bytes(&document)?);
        if json.len() > PAGE_BYTES {
            let preview = doc! { "_id": id.unwrap_or(Bson::Null) };
            let preview = ejson::encode(preview)?;
            documents.push(ResultDocument {
                json: if preview.len() > 4096 {
                    "{}".into()
                } else {
                    preview
                },
                editable: false,
                oversized: true,
            });
            continue;
        }
        if size + json.len() > PAGE_BYTES {
            more = true;
            break;
        }
        size += json.len();
        documents.push(ResultDocument {
            editable,
            json,
            oversized: false,
        });
    }
    Ok(Page {
        next_offset: more.then_some(offset + documents.len() as u32),
        documents,
        elapsed_ms: started.elapsed().as_millis().try_into().unwrap_or(u64::MAX),
    })
}

fn parse_pipeline(text: &str) -> Result<Vec<Document>, String> {
    if text.len() > INPUT_BYTES {
        return Err("El pipeline admite hasta 1 MiB.".into());
    }
    let Bson::Array(stages) = ejson::parse(text)? else {
        return Err("Escribe un array de etapas para la agregación.".into());
    };
    if stages.len() > 100
        || !stages.iter().all(|stage| {
            matches!(stage, Bson::Document(document) if document.len() == 1)
                && readonly_pipeline(stage)
        })
    {
        return Err("Usa hasta 100 etapas de lectura. Las agregaciones de Kubo no escriben en otras colecciones.".into());
    }
    Ok(stages
        .into_iter()
        .filter_map(|value| match value {
            Bson::Document(stage) => Some(stage),
            _ => None,
        })
        .collect())
}

fn readonly_pipeline(value: &Bson) -> bool {
    // Inspect stage names, including nested pipelines passed to facets and join stages.
    match value {
        Bson::Document(document) => document.iter().all(|(key, value)| {
            !matches!(key.as_str(), "$out" | "$merge" | "$changeStream") && readonly_pipeline(value)
        }),
        Bson::Array(values) => values.iter().all(readonly_pipeline),
        _ => true,
    }
}

fn compare_and_swap(original: &Document, id: &Bson) -> Result<Document, String> {
    if ejson::bytes(original)?.len() > EDIT_BYTES {
        return Err("El documento supera el límite de edición con control de concurrencia.".into());
    }
    // MongoDB's equality accepts equivalent numbers of different BSON types. Check types
    // at every nested path in the same command, under simple collation.
    let mut nodes = 0;
    let types = typed_match(
        &Bson::Document(original.clone()),
        Bson::String("$$ROOT".into()),
        0,
        &mut nodes,
    )?;
    Ok(doc! { "_id": { "$eq": id.clone() }, "$expr": { "$and": [
        { "$eq": ["$$ROOT", { "$literal": original.clone() }] }, types
    ] } })
}

fn typed_match(
    value: &Bson,
    expression: Bson,
    depth: usize,
    nodes: &mut usize,
) -> Result<Document, String> {
    *nodes += 1;
    if *nodes > 512 || depth > 12 {
        return Err(
            "El documento es demasiado complejo para editarlo con control de concurrencia.".into(),
        );
    }
    let bson_type = match value {
        Bson::Double(_) => "double",
        Bson::String(_) => "string",
        Bson::Array(_) => "array",
        Bson::Document(_) => "object",
        Bson::Boolean(_) => "bool",
        Bson::Null => "null",
        Bson::RegularExpression(_) => "regex",
        Bson::JavaScriptCode(_) => "javascript",
        Bson::Int32(_) => "int",
        Bson::Int64(_) => "long",
        Bson::Timestamp(_) => "timestamp",
        Bson::Binary(_) => "binData",
        Bson::ObjectId(_) => "objectId",
        Bson::DateTime(_) => "date",
        Bson::Symbol(_) => "symbol",
        Bson::Decimal128(_) => "decimal",
        Bson::Undefined => "undefined",
        Bson::MaxKey => "maxKey",
        Bson::MinKey => "minKey",
        Bson::JavaScriptCodeWithScope(_) | Bson::DbPointer(_) => {
            return Err(
                "El tipo BSON heredado requiere trabajar mediante un respaldo BSON.".into(),
            );
        }
    };
    let mut checks = Vec::new();
    match value {
        Bson::Document(document) => {
            for (key, child) in document {
                let field =
                    doc! { "$getField": { "field": { "$literal": key }, "input": "$$value" } };
                checks.push(typed_match(child, Bson::Document(field), depth + 1, nodes)?);
            }
        }
        Bson::Array(values) => {
            for (index, child) in values.iter().enumerate() {
                let element = doc! { "$arrayElemAt": ["$$value", index as i32] };
                checks.push(typed_match(
                    child,
                    Bson::Document(element),
                    depth + 1,
                    nodes,
                )?);
            }
        }
        Bson::Double(_) | Bson::Decimal128(_) => {
            checks.push(doc! { "$eq": [
                { "$toString": "$$value" }, { "$toString": { "$literal": value.clone() } }
            ] });
        }
        _ => {}
    }
    let type_comparison = doc! { "$eq": [{ "$type": expression.clone() }, bson_type] };
    if checks.is_empty() {
        return Ok(type_comparison);
    }
    Ok(doc! { "$let": {
        "vars": { "value": expression },
        "in": { "$cond": [
            { "$eq": [{ "$type": "$$value" }, bson_type] },
            { "$and": checks },
            false
        ] }
    } })
}

fn conflict() -> String {
    "El documento cambió o se eliminó en otra sesión. Vuelve a consultarlo antes de guardar.".into()
}

fn mutation_result(affected: u64, id: Bson) -> Result<MutationResult, String> {
    Ok(MutationResult {
        affected,
        id_json: ejson::encode(doc! { "_id": id })?,
    })
}

fn operation_key(id: &str) -> Result<(), String> {
    if id.is_empty()
        || id.len() > 80
        || !id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-_".contains(&byte))
    {
        Err("Identificador de operación inválido.".into())
    } else {
        Ok(())
    }
}

async fn run_operation<T>(
    session: &Session,
    id: &str,
    timeout: Duration,
    future: impl Future<Output = Result<T, String>>,
) -> Result<T, String> {
    operation_key(id)?;
    let (sender, mut receiver) = watch::channel(false);
    {
        let mut active = session.operations.lock().await;
        require_open(session)?;
        if active.contains_key(id) {
            return Err("La operación ya está en curso.".into());
        }
        active.insert(id.into(), sender);
    }
    let result = tokio::select! {
        _ = receiver.changed() => Err(CANCELLED.into()),
        result = timed(timeout + Duration::from_secs(2), future) => result,
    };
    session.operations.lock().await.remove(id);
    result
}

async fn timed<T>(
    timeout: Duration,
    future: impl Future<Output = Result<T, String>>,
) -> Result<T, String> {
    tokio::time::timeout(timeout, future).await.map_err(|_| {
        "Se agotó el tiempo de espera. Actualiza antes de repetir una escritura.".to_owned()
    })?
}

fn bson_document(value: &impl Serialize) -> Result<Document, String> {
    mongodb::bson::to_document(value)
        .map_err(|_| "No se pudo procesar la configuración BSON.".into())
}

fn enum_value(value: Option<&impl Serialize>, default: &str) -> Result<String, String> {
    match value {
        Some(value) => mongodb::bson::to_bson(value)
            .ok()
            .and_then(|v| v.as_str().map(str::to_owned))
            .ok_or_else(|| "No se pudo leer la configuración de validación.".into()),
        None => Ok(default.into()),
    }
}

fn error_code(error: &MongoError) -> Option<i32> {
    match error.kind.as_ref() {
        ErrorKind::Command(error) => Some(error.code),
        ErrorKind::Write(WriteFailure::WriteError(error)) => Some(error.code),
        ErrorKind::InsertMany(error) => {
            error.write_errors.as_ref()?.first().map(|issue| issue.code)
        }
        _ => None,
    }
}

fn mongo_error(error: MongoError) -> String {
    match error_code(&error) {
        Some(13) => "La cuenta no tiene permiso para realizar esta operación.",
        Some(18) => "MongoDB no aceptó las credenciales. Comprueba el usuario y la base de autenticación.",
        Some(26) => "La colección ya no existe. Actualiza el catálogo.",
        Some(48) => "El destino ya existe. Elige otro nombre.",
        Some(50) => "MongoDB alcanzó el tiempo máximo de consulta.",
        Some(85 | 86) => "Ya existe un índice incompatible con ese nombre o esas claves.",
        Some(11000) => "La operación produciría una clave duplicada.",
        Some(121) => "El documento no cumple el validador de la colección.",
        Some(_) => "MongoDB rechazó la operación. Revisa el objeto, la consulta y los permisos.",
        None => match error.kind.as_ref() {
            ErrorKind::Authentication { .. } => "MongoDB no aceptó las credenciales. Comprueba el usuario y la base de autenticación.",
            ErrorKind::ServerSelection { .. } | ErrorKind::Io(_) => "No se pudo contactar MongoDB en la dirección local indicada.",
            _ => "MongoDB no completó la operación. Actualiza el estado antes de reintentar.",
        },
    }.into()
}

async fn admin_operation(client: &Client, input: AdminInput) -> Result<(), String> {
    let target = input.target;
    user_database(&target.database)?;
    let db = client.database(&target.database);
    if matches!(input.action, AdminAction::DropDatabase) {
        confirm(input.confirmation.as_deref(), &target.database)?;
        return db.drop().await.map_err(mongo_error);
    }
    user_target(&target)?;
    match input.action {
        AdminAction::CreateCollection => db
            .create_collection(&target.collection)
            .await
            .map_err(mongo_error),
        AdminAction::RenameCollection => {
            require_writable(client, &target).await?;
            confirm(input.confirmation.as_deref(), &namespace(&target))?;
            let destination = Target {
                database: target.database.clone(),
                collection: required(input.name.as_deref())?.into(),
            };
            user_target(&destination)?;
            rename(client, &target, &destination).await
        }
        AdminAction::DropCollection => {
            confirm(input.confirmation.as_deref(), &namespace(&target))?;
            collection(client, &target)?
                .drop()
                .await
                .map_err(mongo_error)
        }
        AdminAction::SetValidator => {
            require_writable(client, &target).await?;
            confirm(input.confirmation.as_deref(), &namespace(&target))?;
            let validator = input_doc(required(input.json.as_deref())?)?;
            let level = input.validation_level.as_deref().unwrap_or("strict");
            let action = input.validation_action.as_deref().unwrap_or("error");
            if !matches!(level, "off" | "moderate" | "strict")
                || !matches!(action, "warn" | "error" | "errorAndLog")
            {
                return Err("Nivel o acción de validación inválido.".into());
            }
            db.run_command(doc! { "collMod": &target.collection, "validator": validator,
                "validationLevel": level, "validationAction": action, "maxTimeMS": COMMAND_TIME.as_millis() as i64 })
                .await.map_err(mongo_error)?;
            Ok(())
        }
        AdminAction::CreateIndex => {
            require_writable(client, &target).await?;
            let name = required(input.name.as_deref())?;
            index_name(name)?;
            let keys = input_doc(required(input.json.as_deref())?)?;
            if keys.is_empty()
                || !keys
                    .values()
                    .all(|value| matches!(value, Bson::Int32(1 | -1) | Bson::Int64(1 | -1)))
            {
                return Err("Define claves de índice con direcciones 1 o -1.".into());
            }
            let model = IndexModel::builder()
                .keys(keys)
                .options(
                    mongodb::options::IndexOptions::builder()
                        .name(name.to_owned())
                        .unique(input.unique.unwrap_or(false))
                        .build(),
                )
                .build();
            collection(client, &target)?
                .create_index(model)
                .max_time(COMMAND_TIME)
                .await
                .map_err(mongo_error)?;
            Ok(())
        }
        AdminAction::DropIndex => {
            require_writable(client, &target).await?;
            let name = required(input.name.as_deref())?;
            index_name(name)?;
            confirm(input.confirmation.as_deref(), name)?;
            collection(client, &target)?
                .drop_index(name)
                .max_time(COMMAND_TIME)
                .await
                .map_err(mongo_error)
        }
        AdminAction::DropDatabase => unreachable!(),
    }
}

fn index_name(name: &str) -> Result<(), String> {
    if name.is_empty()
        || name.len() > 127
        || matches!(name, "*" | "_id_")
        || name.chars().any(char::is_control)
    {
        Err("Elige un nombre de índice válido y diferente de _id_.".into())
    } else {
        Ok(())
    }
}

async fn rename(client: &Client, source: &Target, destination: &Target) -> Result<(), String> {
    client.database("admin").run_command(doc! {
        "renameCollection": namespace(source), "to": namespace(destination), "dropTarget": false,
        "maxTimeMS": COMMAND_TIME.as_millis() as i64
    }).await.map_err(mongo_error)?;
    Ok(())
}
