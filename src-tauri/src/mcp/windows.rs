//! Private named-pipe transport for the MCP bridge on Windows.
//!
//! Same line-delimited JSON protocol as the Unix socket bridge. The pipe is created
//! with a protected DACL that grants access only to the current user, refuses remote
//! clients and uses the first-instance flag so a second Kubo cannot share it. Before
//! sending any credential the client checks that the pipe server runs as the same user.
use super::*;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    ffi::c_void,
    os::windows::io::AsRawHandle,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};
use tokio::{
    io::{AsyncBufRead, AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    net::windows::named_pipe::{ClientOptions, NamedPipeClient, NamedPipeServer, ServerOptions},
    sync::Mutex,
    task::JoinSet,
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, LocalFree, HANDLE},
    Security::{
        Authorization::{
            ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW,
            SDDL_REVISION_1,
        },
        GetTokenInformation, TokenUser, SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER,
    },
    Storage::FileSystem::SECURITY_IDENTIFICATION,
    System::{
        Pipes::GetNamedPipeServerProcessId,
        Threading::{
            GetCurrentProcess, OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION,
        },
    },
};
const OFFLINE: &str =
    "Abre Kubo, activa MCP y autoriza este cliente en Configuración → Agentes de IA.";
const ERROR_PIPE_BUSY: i32 = 231;
/// Closes a Win32 handle when dropped.
struct Owned(HANDLE);
impl Drop for Owned {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { CloseHandle(self.0) };
        }
    }
}
fn token_sid(token: HANDLE) -> Result<String, String> {
    unsafe {
        let mut length = 0u32;
        GetTokenInformation(token, TokenUser, std::ptr::null_mut(), 0, &mut length);
        if length == 0 {
            return Err("No se pudo identificar al usuario de Windows.".into());
        }
        // u64 elements keep the buffer aligned for the pointers inside TOKEN_USER.
        let mut buffer = vec![0u64; (length as usize).div_ceil(8)];
        if GetTokenInformation(
            token,
            TokenUser,
            buffer.as_mut_ptr() as *mut c_void,
            length,
            &mut length,
        ) == 0
        {
            return Err("No se pudo identificar al usuario de Windows.".into());
        }
        let user = &*(buffer.as_ptr() as *const TOKEN_USER);
        let mut wide: *mut u16 = std::ptr::null_mut();
        if ConvertSidToStringSidW(user.User.Sid, &mut wide) == 0 || wide.is_null() {
            return Err("No se pudo identificar al usuario de Windows.".into());
        }
        let mut count = 0usize;
        while *wide.add(count) != 0 {
            count += 1;
        }
        let sid = String::from_utf16_lossy(std::slice::from_raw_parts(wide, count));
        LocalFree(wide as *mut c_void);
        Ok(sid)
    }
}
pub fn current_user_sid() -> Result<String, String> {
    unsafe {
        let mut token: HANDLE = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return Err("No se pudo identificar al usuario de Windows.".into());
        }
        let token = Owned(token);
        token_sid(token.0)
    }
}
pub fn socket_path() -> PathBuf {
    PathBuf::from(format!(
        r"\\.\pipe\kubo-mcp-{}",
        current_user_sid().unwrap_or_default()
    ))
}
/// One pipe instance reachable only by `sid`.
fn create_instance(name: &str, sid: &str, first: bool) -> std::io::Result<NamedPipeServer> {
    let sddl: Vec<u16> = format!("D:P(A;;GA;;;{sid})")
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let mut descriptor: *mut c_void = std::ptr::null_mut();
    let converted = unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            sddl.as_ptr(),
            SDDL_REVISION_1,
            &mut descriptor,
            std::ptr::null_mut(),
        )
    };
    if converted == 0 {
        return Err(std::io::Error::last_os_error());
    }
    let mut attributes = SECURITY_ATTRIBUTES {
        nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: descriptor,
        bInheritHandle: 0,
    };
    let result = unsafe {
        ServerOptions::new()
            .first_pipe_instance(first)
            .reject_remote_clients(true)
            .create_with_security_attributes_raw(name, &mut attributes as *mut _ as *mut c_void)
    };
    unsafe { LocalFree(descriptor) };
    result
}
/// The process serving the pipe must belong to the same user, or credentials are not sent.
fn verify_server(handle: HANDLE, ours: &str) -> Result<(), String> {
    const UNTRUSTED: &str = "El servidor del puente MCP no pertenece a tu usuario.";
    unsafe {
        let mut pid = 0u32;
        if GetNamedPipeServerProcessId(handle, &mut pid) == 0 {
            return Err(UNTRUSTED.into());
        }
        let process = Owned(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid));
        if process.0.is_null() {
            return Err(UNTRUSTED.into());
        }
        let mut token: HANDLE = std::ptr::null_mut();
        if OpenProcessToken(process.0, TOKEN_QUERY, &mut token) == 0 {
            return Err(UNTRUSTED.into());
        }
        let token = Owned(token);
        if token_sid(token.0)? == ours {
            Ok(())
        } else {
            Err(UNTRUSTED.into())
        }
    }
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
}
impl Drop for Server {
    fn drop(&mut self) {
        self.task.abort();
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
        let sid = current_user_sid()?;
        let name = path.to_str().ok_or("Ruta MCP inválida.")?.to_owned();
        let first = create_instance(&name, &sid, true).map_err(|e| {
            if e.kind() == std::io::ErrorKind::PermissionDenied {
                "Otra instancia de Kubo ya tiene MCP activo.".to_owned()
            } else {
                "No se pudo iniciar el puente privado MCP.".to_owned()
            }
        })?;
        self.state.set_enabled(true).await?;
        let state = self.state.clone();
        let task = tokio::spawn(async move {
            let mut tasks = JoinSet::new();
            let mut next = first;
            loop {
                let event = tokio::select! {
                    connected = next.connect() => Some(connected),
                    Some(_) = tasks.join_next(), if !tasks.is_empty() => None,
                };
                let Some(connected) = event else { continue };
                if connected.is_err() {
                    break;
                }
                let Ok(replacement) = create_instance(&name, &sid, false) else {
                    break;
                };
                let pipe = std::mem::replace(&mut next, replacement);
                if tasks.len() >= 64 {
                    continue;
                }
                let state = state.clone();
                let backend = backend.clone();
                tasks.spawn(async move {
                    let _ = serve_pipe(pipe, state, backend).await;
                });
            }
        });
        *server = Some(Server { task });
        Ok(())
    }
    pub fn shutdown(&self) {
        self.state.halt();
        if let Ok(mut server) = self.server.try_lock() {
            server.take();
        }
    }
}
async fn serve_pipe(
    pipe: NamedPipeServer,
    state: Arc<State>,
    backend: Arc<dyn Backend>,
) -> Result<(), String> {
    let (read, mut write) = tokio::io::split(pipe);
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
async fn connect(name: &str) -> Result<NamedPipeClient, String> {
    for _ in 0..40 {
        match ClientOptions::new()
            .security_qos_flags(SECURITY_IDENTIFICATION)
            .open(name)
        {
            Ok(client) => return Ok(client),
            Err(e) if e.raw_os_error() == Some(ERROR_PIPE_BUSY) => {
                tokio::time::sleep(Duration::from_millis(25)).await
            }
            Err(_) => return Err(OFFLINE.to_owned()),
        }
    }
    Err(OFFLINE.to_owned())
}
pub(super) async fn relay_at(
    path: &Path,
    id: &str,
    token: &str,
    tool: &str,
    args: Value,
) -> Result<Value, String> {
    let name = path.to_str().ok_or(OFFLINE)?;
    let ours = current_user_sid()?;
    let pipe = connect(name).await?;
    verify_server(pipe.as_raw_handle() as HANDLE, &ours)?;
    let (read, mut write) = tokio::io::split(pipe);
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
/// Real bridge on a unique pipe name with an ephemeral credential store.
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
    let directory = tempfile::tempdir().unwrap();
    let unique = directory
        .path()
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    let path = PathBuf::from(format!(
        r"\\.\pipe\kubo-mcp-test-{}-{}",
        std::process::id(),
        unique
    ));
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
    use crate::mcp::tests::{FakeBackend, MemoryStore};
    #[tokio::test]
    async fn frame_limits() {
        assert!(frame(&mut BufReader::new(&b"12345\n"[..]), 5)
            .await
            .is_err());
        assert!(frame(&mut BufReader::new(&b"123"[..]), 20).await.is_err());
        assert_eq!(
            frame(&mut BufReader::new(&b"{}\n"[..]), 20).await.unwrap(),
            b"{}\n"
        );
    }
    #[test]
    fn current_user_sid_is_well_formed() {
        let sid = current_user_sid().unwrap();
        assert!(sid.starts_with("S-1-5-"), "unexpected SID: {sid}");
        assert!(socket_path().to_string_lossy().ends_with(&sid));
    }
    #[tokio::test]
    async fn pipe_round_trip_rejects_a_wrong_token() {
        let (runtime, _dir, path, id, token) = fixture().await;
        let good = relay_at(&path, &id, &token, "kubo_status", json!({})).await;
        let wrong = "0".repeat(token.len());
        let bad = relay_at(&path, &id, &wrong, "kubo_status", json!({})).await;
        runtime.enabled(false, Arc::new(FakeBackend)).await.unwrap();
        assert!(good.is_ok(), "{good:?}");
        assert!(bad.is_err(), "a wrong token must not be accepted");
    }
    #[tokio::test]
    async fn second_instance_cannot_share_the_pipe() {
        let (runtime, _dir, path, _id, _token) = fixture().await;
        let other = Runtime {
            state: Arc::new(State::new(Arc::new(MemoryStore::default()))),
            server: Mutex::new(None),
        };
        let result = other
            .enabled_at(true, Arc::new(FakeBackend), path.clone())
            .await;
        runtime.enabled(false, Arc::new(FakeBackend)).await.unwrap();
        assert!(result.is_err(), "the first-instance flag must hold");
        assert!(!other.state.snapshot().enabled);
    }
    #[tokio::test]
    async fn absent_pipe_reports_offline() {
        let result = relay_at(
            Path::new(r"\\.\pipe\kubo-mcp-absent-test"),
            "client",
            "token",
            "kubo_status",
            json!({}),
        )
        .await;
        assert_eq!(result.unwrap_err(), OFFLINE);
    }
    #[tokio::test]
    async fn disabling_stops_the_pipe() {
        let (runtime, _dir, path, id, token) = fixture().await;
        runtime.enabled(false, Arc::new(FakeBackend)).await.unwrap();
        let result = relay_at(&path, &id, &token, "kubo_status", json!({})).await;
        assert!(result.is_err());
    }
}
