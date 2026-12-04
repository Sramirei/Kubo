use super::*;
use mongodb::{
    bson::{oid::ObjectId, raw::RawDocumentBuf, Binary},
    options::CreateCollectionOptions,
};
use std::{
    fs::{File, OpenOptions},
    io::{BufRead, BufReader, BufWriter, Read, Write},
    path::{Path, PathBuf},
    sync::{atomic::AtomicBool, Mutex as StdMutex, MutexGuard},
};
use tokio::runtime::Handle;

const TRANSFER_BATCH_BYTES: usize = 4 * 1024 * 1024;
const TRANSFER_BATCH_DOCUMENTS: usize = 128;
const MAX_JSON_LINE: usize = 128 * 1024 * 1024;
const ARCHIVE_KIND: &str = "kubo-mongodb-collection-1";
const DATABASE_KIND: &str = "kubo-mongodb-database-1";

#[derive(Deserialize, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum TransferKind {
    Export,
    Import,
    Backup,
    Restore,
}

#[derive(Deserialize, Clone, Copy, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
enum Scope {
    #[default]
    Collection,
    Database,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferInput {
    pub kind: TransferKind,
    #[serde(default)]
    scope: Scope,
    id: String,
    target: Target,
    confirmation: Option<String>,
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
enum Phase {
    Running,
    Publishing,
    Complete,
    Cancelled,
    Failed,
}

impl Phase {
    fn active(self) -> bool {
        matches!(self, Self::Running | Self::Publishing)
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Job {
    id: String,
    target: Target,
    kind: TransferKind,
    phase: Phase,
    documents: u64,
    bytes: u64,
    error: Option<String>,
}

pub(super) struct TransferJob {
    state: StdMutex<Job>,
    cancelled: AtomicBool,
    finished: watch::Sender<bool>,
}

impl TransferJob {
    fn state(&self) -> MutexGuard<'_, Job> {
        self.state.lock().unwrap_or_else(|error| error.into_inner())
    }

    fn tick(&self, documents: u64, bytes: u64) {
        let mut state = self.state();
        state.documents += documents;
        state.bytes += bytes;
    }

    fn check(&self) -> Result<(), String> {
        if self.cancelled.load(Ordering::Acquire) {
            Err(CANCELLED.into())
        } else {
            Ok(())
        }
    }

    fn publication(&self) -> Result<(), String> {
        let mut state = self.state();
        self.check()?;
        state.phase = Phase::Publishing;
        Ok(())
    }

    pub(super) fn cancel(&self) -> bool {
        let state = self.state();
        if matches!(state.phase, Phase::Running) {
            self.cancelled.store(true, Ordering::Release);
            return true;
        }
        false
    }

    fn finish(&self, result: Result<(), String>) {
        let mut state = self.state();
        match result {
            Ok(()) => state.phase = Phase::Complete,
            Err(error) if error == CANCELLED => state.phase = Phase::Cancelled,
            Err(error) => {
                state.phase = Phase::Failed;
                state.error = Some(error);
            }
        }
        self.finished.send_replace(true);
    }

    pub(super) async fn finished(&self) {
        let mut receiver = self.finished.subscribe();
        let _ = receiver.wait_for(|value| *value).await;
    }
}

pub(super) async fn require_transfer_idle(session: &Session) -> Result<(), String> {
    if session
        .jobs
        .lock()
        .await
        .values()
        .any(|job| job.state().phase.active())
    {
        Err("Espera a que termine la transferencia de esta conexión.".into())
    } else {
        Ok(())
    }
}

impl State {
    pub async fn start_transfer(&self, input: TransferInput, path: PathBuf) -> Result<Job, String> {
        let session = self.session(&input.id).await?;
        validate_path(&path)?;
        match input.scope {
            Scope::Collection => {
                collection(&session.client, &input.target)?;
                if matches!(input.kind, TransferKind::Import | TransferKind::Restore) {
                    user_target(&input.target)?;
                    confirm(input.confirmation.as_deref(), &namespace(&input.target))?;
                }
            }
            Scope::Database => {
                user_database(&input.target.database)?;
                if !input.target.collection.is_empty()
                    || !matches!(input.kind, TransferKind::Backup | TransferKind::Restore)
                {
                    return Err("Selecciona una base y el formato de respaldo BSON.".into());
                }
                if matches!(input.kind, TransferKind::Restore) {
                    confirm(input.confirmation.as_deref(), &input.target.database)?;
                }
            }
        }
        let id = format!("transfer-{}", self.serial.fetch_add(1, Ordering::Relaxed));
        let snapshot = Job {
            id: id.clone(),
            kind: input.kind,
            target: input.target.clone(),
            phase: Phase::Running,
            documents: 0,
            bytes: 0,
            error: None,
        };
        let job = Arc::new(TransferJob {
            state: StdMutex::new(snapshot.clone()),
            cancelled: AtomicBool::new(false),
            finished: watch::channel(false).0,
        });
        {
            let _writes = session.writes.lock().await;
            let mut jobs = session.jobs.lock().await;
            require_open(&session)?;
            if jobs.values().any(|job| job.state().phase.active()) {
                return Err("Ya hay una transferencia activa en esta conexión.".into());
            }
            jobs.clear();
            jobs.insert(id, Arc::clone(&job));
        }
        let runtime = Handle::current();
        let client = session.client.clone();
        tokio::task::spawn_blocking(move || {
            let result = match input.kind {
                TransferKind::Export | TransferKind::Backup => {
                    save(&runtime, &client, &input, &path, &job)
                }
                TransferKind::Import | TransferKind::Restore => {
                    load(&runtime, &client, &input, &path, &job)
                }
            };
            job.finish(result);
        });
        Ok(snapshot)
    }

    pub async fn transfer_status(&self, id: &str, operation_id: &str) -> Result<Job, String> {
        let session = self.session(id).await?;
        let jobs = session.jobs.lock().await;
        let job = jobs
            .get(operation_id)
            .ok_or_else(|| "La transferencia ya no está disponible.".to_owned())?;
        let snapshot = job.state().clone();
        Ok(snapshot)
    }
}

fn validate_path(path: &Path) -> Result<(), String> {
    if !path.is_absolute() || path.file_name().is_none() {
        return Err("Selecciona un archivo local.".into());
    }
    Ok(())
}

fn io_error(_: std::io::Error) -> String {
    "No se pudo completar la lectura o escritura del archivo. Comprueba el destino y el espacio libre.".into()
}

fn request<T>(
    runtime: &Handle,
    future: impl Future<Output = Result<T, MongoError>>,
) -> Result<T, String> {
    runtime.block_on(timed(COMMAND_TIME, async {
        future.await.map_err(mongo_error)
    }))
}

fn plain_index(index: &IndexModel) -> bool {
    index
        .keys
        .values()
        .all(|value| matches!(value, Bson::Int32(1 | -1) | Bson::Int64(1 | -1)))
        && index.options.as_ref().is_some_and(|options| {
            options
                .name
                .as_ref()
                .is_some_and(|name| name == "_id_" || index_name(name).is_ok())
                && options.storage_engine.is_none()
        })
}

fn plain_options(options: &CreateCollectionOptions) -> bool {
    options.capped != Some(true)
        && options.timeseries.is_none()
        && options.clustered_index.is_none()
        && options.view_on.is_none()
        && options.pipeline.is_none()
        && options.storage_engine.is_none()
        && options.index_option_defaults.is_none()
        && options.change_stream_pre_and_post_images.is_none()
        && options.expire_after_seconds.is_none()
}

async fn archive_header(client: &Client, target: &Target) -> Result<Document, String> {
    user_target(target)?;
    let spec = specification(client, target).await?;
    if !writable(&spec) || !plain_options(&spec.options) {
        return Err(
            "El respaldo de Kubo admite colecciones normales con opciones estándar.".into(),
        );
    }
    let mut cursor = collection(client, target)?
        .list_indexes()
        .await
        .map_err(mongo_error)?;
    let mut indexes = Vec::new();
    while let Some(index) = cursor.try_next().await.map_err(mongo_error)? {
        if !plain_index(&index) {
            return Err(
                "La colección tiene índices especiales. Exporta los datos como Extended JSON."
                    .into(),
            );
        }
        if index
            .options
            .as_ref()
            .and_then(|options| options.name.as_deref())
            != Some("_id_")
        {
            indexes.push(bson_document(&index)?);
        }
    }
    Ok(doc! {
        "format": ARCHIVE_KIND,
        "options": bson_document(&spec.options)?,
        "indexes": indexes,
    })
}

fn save(
    runtime: &Handle,
    client: &Client,
    input: &TransferInput,
    path: &Path,
    job: &TransferJob,
) -> Result<(), String> {
    if path.symlink_metadata().is_ok() {
        return Err("El archivo de destino ya existe. Elige un nombre nuevo.".into());
    }
    let parent = path
        .parent()
        .ok_or_else(|| "Selecciona un destino local.".to_owned())?;
    let mut staging = tempfile::NamedTempFile::new_in(parent).map_err(io_error)?;
    let mut output = BufWriter::new(staging.as_file_mut());
    if input.scope == Scope::Database {
        let db = client.database(&input.target.database);
        let mut names = request(runtime, async { db.list_collection_names().await })?;
        if names.is_empty() || names.len() > MAX_OBJECTS {
            return Err(
                "La base debe tener entre 1 y 4096 colecciones para generar el respaldo.".into(),
            );
        }
        names.sort();
        write_frame(&mut output, &doc! { "format": DATABASE_KIND }, job)?;
        for name in &names {
            job.check()?;
            let target = Target {
                database: input.target.database.clone(),
                collection: name.clone(),
            };
            write_collection(runtime, client, &target, &mut output, job, true)?;
        }
        write_footer(&mut output, names.len() as u64, job)?;
    } else {
        write_collection(
            runtime,
            client,
            &input.target,
            &mut output,
            job,
            matches!(input.kind, TransferKind::Backup),
        )?;
    }
    output.flush().map_err(io_error)?;
    drop(output);
    staging.as_file().sync_all().map_err(io_error)?;
    job.publication()?;
    staging
        .persist_noclobber(path)
        .map_err(|_| "No se pudo publicar el archivo sin reemplazar el destino.".to_owned())?;
    Ok(())
}

fn write_frame(
    output: &mut impl Write,
    document: &Document,
    job: &TransferJob,
) -> Result<(), String> {
    let raw = ejson::bytes(document)?;
    if raw.len() > DOCUMENT_BYTES {
        return Err("Los metadatos de respaldo exceden el tamaño máximo de BSON.".into());
    }
    output.write_all(&raw).map_err(io_error)?;
    job.tick(0, raw.len() as u64);
    Ok(())
}

fn write_footer(output: &mut impl Write, count: u64, job: &TransferJob) -> Result<(), String> {
    output.write_all(&0_i32.to_le_bytes()).map_err(io_error)?;
    output.write_all(&count.to_le_bytes()).map_err(io_error)?;
    job.tick(0, 12);
    Ok(())
}

fn write_collection(
    runtime: &Handle,
    client: &Client,
    target: &Target,
    output: &mut impl Write,
    job: &TransferJob,
    backup: bool,
) -> Result<(), String> {
    job.check()?;
    if backup {
        let mut header = runtime.block_on(timed(COMMAND_TIME, archive_header(client, target)))?;
        header.insert("collection", &target.collection);
        write_frame(output, &header, job)?;
    }
    let original = runtime.block_on(timed(COMMAND_TIME, specification(client, target)))?;
    let collection = collection(client, target)?;
    let mut cursor = request(runtime, async {
        collection
            .clone_with_type::<RawDocumentBuf>()
            .find(doc! {})
            .batch_size(16)
            .await
    })?;
    let mut count = 0;
    loop {
        job.check()?;
        let Some(raw) = request(runtime, cursor.try_next())? else {
            break;
        };
        let bytes = if backup {
            output.write_all(raw.as_bytes()).map_err(io_error)?;
            raw.as_bytes().len() as u64
        } else {
            let document: Document = raw
                .clone()
                .try_into()
                .map_err(|_| "El documento no se pudo leer como BSON.".to_owned())?;
            let json = ejson::encode(document)?;
            let roundtrip = ejson::document(&json).and_then(|parsed| ejson::bytes(&parsed));
            if !matches!(roundtrip, Ok(bytes) if bytes == raw.as_bytes()) {
                return Err("Un documento no puede representarse sin pérdida en Extended JSON. Usa un respaldo BSON.".into());
            }
            output.write_all(json.as_bytes()).map_err(io_error)?;
            output.write_all(b"\n").map_err(io_error)?;
            json.len() as u64 + 1
        };
        count += 1;
        job.tick(1, bytes);
    }
    let current = runtime.block_on(timed(COMMAND_TIME, specification(client, target)))?;
    if current.info.uuid != original.info.uuid
        || current.collection_type != original.collection_type
    {
        return Err(
            "La colección cambió durante la copia. Actualiza el catálogo antes de repetirla."
                .into(),
        );
    }
    if backup {
        write_footer(output, count, job)?;
    }
    Ok(())
}

struct RestoreMetadata {
    options: CreateCollectionOptions,
    indexes: Vec<IndexModel>,
}

fn read_metadata(header: Document) -> Result<RestoreMetadata, String> {
    if header.get_str("format").ok() != Some(ARCHIVE_KIND) {
        return Err(invalid_archive());
    }
    let options: CreateCollectionOptions = mongodb::bson::from_document(
        header
            .get_document("options")
            .map_err(|_| invalid_archive())?
            .clone(),
    )
    .map_err(|_| invalid_archive())?;
    if !plain_options(&options) {
        return Err(invalid_archive());
    }
    let models = header.get_array("indexes").map_err(|_| invalid_archive())?;
    if models.len() > 63 {
        return Err(invalid_archive());
    }
    let indexes = models
        .iter()
        .map(|value| {
            let index: IndexModel =
                mongodb::bson::from_bson(value.clone()).map_err(|_| invalid_archive())?;
            if !plain_index(&index)
                || index.options.as_ref().and_then(|v| v.name.as_deref()) == Some("_id_")
            {
                return Err(invalid_archive());
            }
            Ok(index)
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(RestoreMetadata { options, indexes })
}

fn header_document(raw: RawDocumentBuf, job: &TransferJob) -> Result<Document, String> {
    let size = raw.as_bytes().len() as u64;
    let result = raw.try_into().map_err(|_| invalid_archive())?;
    job.tick(0, size);
    Ok(result)
}

fn read_footer(input: &mut BufReader<File>, count: u64, job: &TransferJob) -> Result<(), String> {
    let mut footer = [0_u8; 8];
    input
        .read_exact(&mut footer)
        .map_err(|_| invalid_archive())?;
    if u64::from_le_bytes(footer) != count {
        return Err(invalid_archive());
    }
    job.tick(0, 12);
    Ok(())
}

fn invalid_archive() -> String {
    "El archivo no es un respaldo de colección Kubo válido o está incompleto.".into()
}

fn read_frame(input: &mut impl Read) -> Result<Option<RawDocumentBuf>, String> {
    let mut header = [0_u8; 4];
    input
        .read_exact(&mut header)
        .map_err(|_| invalid_archive())?;
    let size = i32::from_le_bytes(header);
    if size == 0 {
        return Ok(None);
    }
    if !(5..=DOCUMENT_BYTES as i32).contains(&size) {
        return Err(invalid_archive());
    }
    let mut bytes = vec![0; size as usize];
    bytes[..4].copy_from_slice(&header);
    input
        .read_exact(&mut bytes[4..])
        .map_err(|_| invalid_archive())?;
    RawDocumentBuf::from_bytes(bytes)
        .map(Some)
        .map_err(|_| invalid_archive())
}

fn raw_id_present(raw: &RawDocumentBuf) -> Result<(), String> {
    if raw.get("_id").map_err(|_| invalid_archive())?.is_none() {
        return Err(invalid_archive());
    }
    Ok(())
}

fn read_json_line(input: &mut BufReader<File>, buffer: &mut String) -> Result<u64, String> {
    buffer.clear();
    let length = input
        .take(MAX_JSON_LINE as u64 + 1)
        .read_line(buffer)
        .map_err(io_error)?;
    if length > MAX_JSON_LINE {
        return Err("Una línea del archivo excede el tamaño admitido de un documento.".into());
    }
    Ok(length as u64)
}

struct Stage {
    temporary: Target,
    destination: Target,
    uuid: Option<Binary>,
}

fn load(
    runtime: &Handle,
    client: &Client,
    input: &TransferInput,
    path: &Path,
    job: &TransferJob,
) -> Result<(), String> {
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NONBLOCK);
    }
    let file = options.open(path).map_err(io_error)?;
    if !file.metadata().map_err(io_error)?.is_file() {
        return Err("Selecciona un archivo local regular.".into());
    }
    let mut source = BufReader::new(file);
    let db = client.database(&input.target.database);
    let existing = request(runtime, async {
        match input.scope {
            Scope::Collection => {
                db.list_collection_names()
                    .filter(doc! { "name": &input.target.collection })
                    .await
            }
            Scope::Database => db.list_collection_names().await,
        }
    })?;
    if !existing.is_empty() {
        return Err("El destino ya existe. Elige un nombre nuevo.".into());
    }
    let mut stages = Vec::new();
    let result = (|| {
        match (input.scope, input.kind) {
            (Scope::Database, TransferKind::Restore) => {
                let raw = read_frame(&mut source)?.ok_or_else(invalid_archive)?;
                let header = header_document(raw, job)?;
                if header.get_str("format").ok() != Some(DATABASE_KIND) {
                    return Err("Selecciona un respaldo Kubo de una base MongoDB.".into());
                }
                let mut seen = std::collections::HashSet::new();
                while let Some(raw) = read_frame(&mut source)? {
                    job.check()?;
                    let header = header_document(raw, job)?;
                    let collection = header
                        .get_str("collection")
                        .map_err(|_| invalid_archive())?
                        .to_owned();
                    if !seen.insert(collection.clone()) || seen.len() > MAX_OBJECTS {
                        return Err(invalid_archive());
                    }
                    let target = Target {
                        database: input.target.database.clone(),
                        collection,
                    };
                    user_target(&target)?;
                    let metadata = read_metadata(header)?;
                    stage_collection(
                        runtime,
                        client,
                        target,
                        Some(metadata),
                        &mut source,
                        job,
                        &mut stages,
                    )?;
                }
                if stages.is_empty() {
                    return Err(invalid_archive());
                }
                read_footer(&mut source, stages.len() as u64, job)?;
                let staging: std::collections::HashSet<_> = stages
                    .iter()
                    .map(|stage| stage.temporary.collection.as_str())
                    .collect();
                let current = request(runtime, async { db.list_collection_names().await })?;
                if current.len() != stages.len()
                    || current.iter().any(|name| !staging.contains(name.as_str()))
                {
                    return Err(
                        "Otra sesión modificó la base de destino durante la restauración.".into(),
                    );
                }
            }
            (Scope::Collection, TransferKind::Restore) => {
                let raw = read_frame(&mut source)?.ok_or_else(invalid_archive)?;
                let metadata = read_metadata(header_document(raw, job)?)?;
                stage_collection(
                    runtime,
                    client,
                    input.target.clone(),
                    Some(metadata),
                    &mut source,
                    job,
                    &mut stages,
                )?;
            }
            (Scope::Collection, TransferKind::Import) => {
                stage_collection(
                    runtime,
                    client,
                    input.target.clone(),
                    None,
                    &mut source,
                    job,
                    &mut stages,
                )?;
            }
            _ => return Err("Selecciona un tipo de transferencia MongoDB válido.".into()),
        }
        if !source.fill_buf().map_err(io_error)?.is_empty() {
            return Err(invalid_archive());
        }
        job.publication()?;
        for (published, stage) in stages.iter().enumerate() {
            let result = runtime.block_on(timed(
                COMMAND_TIME,
                rename(client, &stage.temporary, &stage.destination),
            ));
            if let Err(error) = result {
                // A publish timeout can be ambiguous, including an in-flight rename.
                let current = runtime
                    .block_on(timed(
                        COMMAND_TIME,
                        specification(client, &stage.destination),
                    ))
                    .ok()
                    .and_then(|spec| spec.info.uuid);
                if current.is_none() || current != stage.uuid {
                    if published > 0 {
                        return Err(format!("{error} Se publicaron {published} colecciones antes de la interrupción."));
                    }
                    return Err(error);
                }
            }
        }
        Ok(())
    })();
    if let Err(error) = result {
        let mut remaining = Vec::new();
        for stage in &stages {
            if cleanup(runtime, client, stage).is_err() {
                remaining.push(stage.temporary.collection.as_str());
            }
        }
        if !remaining.is_empty() {
            return Err(format!(
                "{error} Revisa las colecciones temporales {} en la base elegida.",
                remaining.join(", ")
            ));
        }
        return Err(error);
    }
    Ok(())
}

fn stage_collection(
    runtime: &Handle,
    client: &Client,
    target: Target,
    metadata: Option<RestoreMetadata>,
    source: &mut BufReader<File>,
    job: &TransferJob,
    stages: &mut Vec<Stage>,
) -> Result<(), String> {
    job.check()?;
    let db = client.database(&target.database);
    let temporary = Target {
        database: target.database.clone(),
        collection: format!("kubo_restore_{}", ObjectId::new().to_hex()),
    };
    let mut options = metadata
        .as_ref()
        .map(|value| value.options.clone())
        .unwrap_or_default();
    let validator = options.validator.take();
    let level = options.validation_level.take();
    let action = options.validation_action.take();
    request(runtime, async {
        db.create_collection(&temporary.collection)
            .with_options(options)
            .await
    })?;
    stages.push(Stage {
        temporary: temporary.clone(),
        destination: target,
        uuid: None,
    });
    let spec = runtime.block_on(timed(COMMAND_TIME, specification(client, &temporary)))?;
    let stage_uuid = spec
        .info
        .uuid
        .ok_or_else(|| "MongoDB no identificó la colección temporal.".to_owned())?;
    stages.last_mut().expect("stage registered").uuid = Some(stage_uuid);

    let staged = db.collection::<RawDocumentBuf>(&temporary.collection);
    let mut line = String::new();
    let mut count = 0;
    let mut batch = ImportBatch::default();
    loop {
        job.check()?;
        let (raw, bytes) = match &metadata {
            Some(_) => match read_frame(source)? {
                Some(raw) => {
                    raw_id_present(&raw)?;
                    let bytes = raw.as_bytes().len() as u64;
                    (raw, bytes)
                }
                None => {
                    batch.flush(runtime, &staged, job)?;
                    read_footer(source, count, job)?;
                    break;
                }
            },
            None => {
                let bytes = read_json_line(source, &mut line)?;
                if bytes == 0 {
                    break;
                }
                if line.trim().is_empty() {
                    job.tick(0, bytes);
                    continue;
                }
                let mut document = ejson::document(&line).map_err(|_| {
                    "El archivo contiene un documento Extended JSON inválido.".to_owned()
                })?;
                if !document.contains_key("_id") {
                    document.insert("_id", ObjectId::new());
                }
                ejson::document_id(&document)?;
                let raw = RawDocumentBuf::from_bytes(ejson::bytes(&document)?)
                    .map_err(|_| "El documento no se pudo convertir a BSON.".to_owned())?;
                if raw.as_bytes().len() > DOCUMENT_BYTES {
                    return Err("El documento excede 16 MiB en BSON.".into());
                }
                (raw, bytes)
            }
        };
        if batch.would_exceed(raw.as_bytes().len()) {
            batch.flush(runtime, &staged, job)?;
        }
        count += 1;
        batch.push(raw, bytes);
    }
    batch.flush(runtime, &staged, job)?;
    if let Some(meta) = metadata {
        for index in meta.indexes {
            job.check()?;
            request(runtime, async {
                staged.create_index(index).max_time(COMMAND_TIME).await
            })?;
        }
        if validator.is_some() || level.is_some() || action.is_some() {
            let command = doc! {
                "collMod": &temporary.collection,
                "validator": validator.unwrap_or_default(),
                "validationLevel": enum_value(level.as_ref(), "strict")?,
                "validationAction": enum_value(action.as_ref(), "error")?,
                "maxTimeMS": COMMAND_TIME.as_millis() as i64,
            };
            request(runtime, async { db.run_command(command).await })?;
        }
    }
    Ok(())
}

#[derive(Default)]
struct ImportBatch {
    docs: Vec<RawDocumentBuf>,
    wire_bytes: usize,
    file_bytes: u64,
}

impl ImportBatch {
    fn would_exceed(&self, next: usize) -> bool {
        !self.docs.is_empty()
            && (self.wire_bytes + next > TRANSFER_BATCH_BYTES
                || self.docs.len() >= TRANSFER_BATCH_DOCUMENTS)
    }

    fn push(&mut self, value: RawDocumentBuf, file_bytes: u64) {
        self.wire_bytes += value.as_bytes().len();
        self.file_bytes += file_bytes;
        self.docs.push(value);
    }

    fn flush(
        &mut self,
        runtime: &Handle,
        staged: &Collection<RawDocumentBuf>,
        job: &TransferJob,
    ) -> Result<(), String> {
        if self.docs.is_empty() {
            return Ok(());
        }
        job.check()?;
        let result = request(runtime, async { staged.insert_many(&self.docs).await })?;
        job.tick(result.inserted_ids.len() as u64, self.file_bytes);
        self.docs.clear();
        self.wire_bytes = 0;
        self.file_bytes = 0;
        Ok(())
    }
}

fn cleanup(runtime: &Handle, client: &Client, stage: &Stage) -> Result<(), String> {
    let db = client.database(&stage.temporary.database);
    let existing = request(runtime, async {
        db.list_collection_names()
            .filter(doc! { "name": &stage.temporary.collection })
            .await
    })?;
    if existing.is_empty() {
        return Ok(());
    }
    let uuid = stage
        .uuid
        .as_ref()
        .ok_or_else(|| "Colección temporal sin UUID reconocido.".to_owned())?;
    let command = doc! {
        "drop": &stage.temporary.collection, "collectionUUID": uuid.clone(),
        "maxTimeMS": COMMAND_TIME.as_millis() as i64,
    };
    request(runtime, async { db.run_command(command).await })?;
    Ok(())
}
