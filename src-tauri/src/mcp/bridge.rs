use super::*;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::os::unix::fs::{FileTypeExt, MetadataExt, PermissionsExt};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};
use tokio::{
    io::{AsyncBufRead, AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    net::{UnixListener, UnixStream},
    sync::Mutex,
    task::JoinSet,
};
const OFFLINE: &str =
    "Abre Kubo, activa MCP y autoriza este cliente en Configuración → Agentes de IA.";
pub fn socket_path() -> PathBuf {
    PathBuf::from(format!("/tmp/kubo-mcp-{}/bridge.sock", unsafe {
        libc::geteuid()
    }))
}
pub fn private_directory(dir: &Path) -> Result<(), String> {
    if !dir.is_absolute() {
        return Err("Ruta MCP inválida.".into());
    }
    match std::fs::symlink_metadata(dir) {
        Ok(m) => {
            if !m.is_dir()
                || m.file_type().is_symlink()
                || m.uid() != unsafe { libc::geteuid() }
                || m.mode() & 0o777 != 0o700
            {
                return Err("El directorio MCP no es privado o pertenece a otro usuario.".into());
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            use std::os::unix::fs::DirBuilderExt;
            let mut b = std::fs::DirBuilder::new();
            b.mode(0o700);
            b.create(dir)
                .map_err(|_| "No se pudo crear el directorio privado MCP.".to_owned())?;
        }
        Err(_) => return Err("No se pudo verificar el directorio MCP.".into()),
    }
    Ok(())
}
fn verify_directory(dir: &Path) -> Result<(), String> {
    let m = std::fs::symlink_metadata(dir).map_err(|_| OFFLINE.to_owned())?;
    if !dir.is_absolute()
        || !m.is_dir()
        || m.file_type().is_symlink()
        || m.uid() != unsafe { libc::geteuid() }
        || m.mode() & 0o777 != 0o700
    {
        return Err(
            "El directorio MCP dejó de ser privado. Desactiva y revisa su propietario y permisos."
                .into(),
        );
    }
    Ok(())
}
fn verify_socket(path: &Path) -> Result<std::fs::Metadata, String> {
    let m = std::fs::symlink_metadata(path).map_err(|_| OFFLINE.to_owned())?;
    if !m.file_type().is_socket()
        || m.uid() != unsafe { libc::geteuid() }
        || m.mode() & 0o777 != 0o600
    {
        return Err("El socket MCP no es privado.".into());
    }
    Ok(m)
}
pub async fn frame<R: AsyncBufRead + Unpin>(
    reader: &mut R,
    limit: usize,
) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    reader
        .take(limit as u64 + 1)
        .read_until(b'\n', &mut bytes)
        .await
        .map_err(|_| OFFLINE.to_owned())?;
    if bytes.len() > limit || bytes.last() != Some(&b'\n') {
        return Err("Mensaje MCP incompleto o superior al límite.".into());
    }
    Ok(bytes)
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Request {
    client: String,
    token: String,
    tool: String,
    args: Value,
}
struct Server {
    task: tokio::task::JoinHandle<()>,
    path: PathBuf,
    inode: u64,
}
impl Drop for Server {
    fn drop(&mut self) {
        self.task.abort();
        if std::fs::symlink_metadata(&self.path).is_ok_and(|m| m.ino() == self.inode) {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}
pub struct Runtime {
    pub state: Arc<State>,
    server: Mutex<Option<Server>>,
}
impl Runtime {
    pub fn new() -> Self {
        Self {
            state: Arc::new(State::new(Arc::new(NativeStore))),
            server: Mutex::new(None),
        }
    }
    pub async fn enabled(&self, enabled: bool, backend: Arc<dyn Backend>) -> Result<(), String> {
        self.enabled_at(enabled, backend, socket_path()).await
    }
    async fn enabled_at(
        &self,
        enabled: bool,
        backend: Arc<dyn Backend>,
        path: PathBuf,
    ) -> Result<(), String> {
        let mut server = self.server.lock().await;
        if !enabled {
            let result = self.state.set_enabled(false).await;
            server.take();
            return result;
        }
        if server.is_some() {
            return Ok(());
        }
        if path.as_os_str().len() > 100 {
            return Err("La ruta del socket MCP es demasiado larga.".into());
        }
        private_directory(path.parent().ok_or("Ruta inválida.")?)?;
        if std::fs::symlink_metadata(&path).is_ok() {
            let old = verify_socket(&path)?;
            match tokio::time::timeout(Duration::from_millis(300), UnixStream::connect(&path)).await
            {
                Ok(Ok(_)) => return Err("Otra instancia de Kubo ya tiene MCP activo.".into()),
                Ok(Err(e)) if e.raw_os_error() == Some(libc::ECONNREFUSED) => {
                    if std::fs::symlink_metadata(&path)
                        .map_err(|_| "El socket cambió.")?
                        .ino()
                        != old.ino()
                    {
                        return Err("El socket cambió. Vuelve a intentar.".into());
                    }
                    std::fs::remove_file(&path)
                        .map_err(|_| "No se pudo retirar el socket obsoleto.")?;
                }
                _ => return Err("No se pudo comprobar el propietario del socket MCP.".into()),
            }
        }
        let listener = UnixListener::bind(&path)
            .map_err(|_| "No se pudo iniciar el puente privado MCP.".to_owned())?;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))
            .map_err(|_| "No se pudo proteger el socket MCP.".to_owned())?;
        let inode = verify_socket(&path)?.ino();
        self.state.set_enabled(true).await?;
        let state = self.state.clone();
        let task = tokio::spawn(async move {
            let mut tasks = JoinSet::new();
            loop {
                tokio::select! {accepted=listener.accept()=>{let Ok((socket,_))=accepted else{break;};if tasks.len()>=64{continue;}let state=state.clone();let backend=backend.clone();tasks.spawn(async move{let _=serve_socket(socket,state,backend).await;});},Some(_)=tasks.join_next(),if !tasks.is_empty()=>{}}
            }
        });
        *server = Some(Server { task, path, inode });
        Ok(())
    }
    pub fn shutdown(&self) {
        self.state.halt();
        if let Ok(mut server) = self.server.try_lock() {
            server.take();
        }
    }
}
async fn serve_socket(
    socket: UnixStream,
    state: Arc<State>,
    backend: Arc<dyn Backend>,
) -> Result<(), String> {
    let (read, mut write) = socket.into_split();
    let mut read = BufReader::new(read);
    let bytes = tokio::time::timeout(Duration::from_secs(3), frame(&mut read, 65536))
        .await
        .map_err(|_| "Tiempo máximo de autenticación.".to_owned())??;
    let request: Request =
        serde_json::from_slice(&bytes).map_err(|_| "Petición inválida.".to_owned())?;
    let result = tokio::select! {result=state.call(&request.client,&request.token,&request.tool,request.args,backend.as_ref())=>result,_=read.fill_buf()=>return Ok(())};
    let response = match result {
        Ok(result) => json!({"result":result}),
        Err(error) => json!({"error":error}),
    };
    let mut bytes = serde_json::to_vec(&response).map_err(|_| "Respuesta inválida.".to_owned())?;
    if bytes.len() > 262143 {
        bytes = b"{\"error\":\"Respuesta MCP demasiado grande.\"}".to_vec();
    }
    bytes.push(b'\n');
    tokio::time::timeout(Duration::from_secs(3), write.write_all(&bytes))
        .await
        .map_err(|_| "Cliente MCP no responde.".to_owned())?
        .map_err(|_| OFFLINE.to_owned())
}
pub async fn relay(id: &str, token: &str, tool: &str, args: Value) -> Result<Value, String> {
    relay_at(&socket_path(), id, token, tool, args).await
}
pub(super) async fn relay_at(
    path: &Path,
    id: &str,
    token: &str,
    tool: &str,
    args: Value,
) -> Result<Value, String> {
    verify_directory(path.parent().ok_or(OFFLINE)?)?;
    verify_socket(path)?;
    let socket = UnixStream::connect(path)
        .await
        .map_err(|_| OFFLINE.to_owned())?;
    let (read, mut write) = socket.into_split();
    let mut request = serde_json::to_vec(&Request {
        client: id.into(),
        token: token.into(),
        tool: tool.into(),
        args,
    })
    .map_err(|_| "Petición inválida.".to_owned())?;
    request.push(b'\n');
    if request.len() > 65536 {
        return Err("La petición supera 64 KiB.".into());
    }
    write
        .write_all(&request)
        .await
        .map_err(|_| OFFLINE.to_owned())?;
    let bytes = tokio::time::timeout(
        Duration::from_secs(17),
        frame(&mut BufReader::new(read), 262144),
    )
    .await
    .map_err(|_| "El puente MCP no respondió a tiempo.".to_owned())??;
    let response: Value =
        serde_json::from_slice(&bytes).map_err(|_| "Respuesta inválida del puente.".to_owned())?;
    if let Some(error) = response["error"].as_str() {
        return Err(error.into());
    }
    response
        .get("result")
        .cloned()
        .ok_or("Respuesta inválida del puente.".into())
}
#[cfg(test)]
pub(super) async fn fixture() -> (Runtime, tempfile::TempDir, PathBuf, String, String) {
    fixture_with(Arc::new(super::tests::FakeBackend), super::tests::grant()).await
}
/// Puente real en un directorio temporal, con almacén efímero.
#[cfg(test)]
pub(super) async fn fixture_with(
    backend: Arc<dyn Backend>,
    grant: GrantInput,
) -> (Runtime, tempfile::TempDir, PathBuf, String, String) {
    let store = Arc::new(super::tests::MemoryStore::default());
    let runtime = Runtime {
        state: Arc::new(State::new(store.clone())),
        server: Mutex::new(None),
    };
    let directory = tempfile::Builder::new()
        .prefix("km")
        .tempdir_in("/tmp")
        .unwrap();
    let path = directory.path().join("ipc/bridge.sock");
    runtime
        .enabled_at(true, backend.clone(), path.clone())
        .await
        .unwrap();
    let client = runtime.state.create(grant, backend.as_ref()).await.unwrap();
    let token = store.get(&client.id).unwrap();
    (runtime, directory, path, client.id, token)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn frame_limits_and_private_directory() {
        assert!(frame(&mut BufReader::new(&b"12345\n"[..]), 5)
            .await
            .is_err());
        assert!(frame(&mut BufReader::new(&b"123"[..]), 20).await.is_err());
        assert_eq!(
            frame(&mut BufReader::new(&b"{}\n"[..]), 20).await.unwrap(),
            b"{}\n"
        );
        let dir = tempfile::tempdir().unwrap();
        let private = dir.path().join("ipc");
        private_directory(&private).unwrap();
        std::fs::set_permissions(&private, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert!(private_directory(&private).is_err());
        let link = dir.path().join("link");
        std::os::unix::fs::symlink(&private, &link).unwrap();
        assert!(private_directory(&link).is_err());
    }
    #[tokio::test]
    async fn insecure_parent_is_rejected_before_transmitting_credentials() {
        let (runtime, _dir, path, id, token) = fixture().await;
        std::fs::set_permissions(
            path.parent().unwrap(),
            std::fs::Permissions::from_mode(0o755),
        )
        .unwrap();
        let result = relay_at(&path, &id, &token, "kubo_status", json!({})).await;
        std::fs::set_permissions(
            path.parent().unwrap(),
            std::fs::Permissions::from_mode(0o700),
        )
        .unwrap();
        runtime
            .enabled(false, Arc::new(super::super::tests::FakeBackend))
            .await
            .unwrap();
        assert!(
            result.is_err(),
            "relay must reject a parent directory that is no longer private"
        );
    }
}
