use super::*;

// Vite 8. The wrapper is constant, outside the project. Data travels as JSON,
// never executable source. loadConfigFromFile preserves async/function configs.
pub(super) const WRAPPER: &str = r#"import {pathToFileURL} from 'node:url'
import {resolve} from 'node:path'
const key=Symbol.for('kubo.vite.instance')
const {port,proxy,path,secret}=globalThis[key]??=JSON.parse(process.env.KUBO_VITE)
delete process.env.KUBO_VITE
const {loadConfigFromFile}=await import(pathToFileURL(resolve('node_modules/vite/dist/node/index.js')))
export default async env=>{
 const loaded=await loadConfigFromFile(env,undefined,process.cwd())
 const config=loaded?.config??{}
 const host='127.0.0.1'
 const hosts=[host+':'+port,...(proxy?[proxy.domain+':'+proxy.port,proxy.domain]:[])]
 const allowedHosts=proxy?[proxy.domain]:[]
 const origins=hosts.map(h=>'http://'+h)
 const guard={
  name:'kubo-local',enforce:'pre',
  configResolved(c){
   if(c.server.host!==host||c.server.port!==port||!c.server.strictPort||c.server.https||c.server.middlewareMode||c.server.allowedHosts===true)
    throw Error('Configuración de red incompatible con Kubo')
   const ws=c.server.ws
   if((proxy&&(c.server.hmr===false||ws===false))||ws?.server||
      (ws?.port!=null&&ws.port!==port)||(ws?.host!=null&&ws.host!==(proxy?.domain??host))||
      (ws?.clientPort!=null&&ws.clientPort!==(proxy?.port??port))||(ws?.protocol!=null&&ws.protocol!=='ws')||
      (proxy&&(ws?.host!==proxy.domain||ws?.clientPort!==proxy.port)))
    throw Error('WebSocket incompatible con Kubo')
  },
  configureServer(s){
   const valid=req=>hosts.includes(req.headers.host)&&(!req.headers.origin||origins.includes(req.headers.origin))
   s.httpServer?.prependListener('upgrade',(req,socket)=>{if(!valid(req))socket.destroy()})
   s.middlewares.use((req,res,next)=>{
    if(!valid(req)){res.statusCode=403;res.end();return}
    if(req.url!==path||req.method!=='GET')return next()
    res.setHeader('Cache-Control','no-store')
    res.setHeader('X-Kubo-Instance',secret)
    res.statusCode=204
    res.end()
   })
  }
 }
 if(proxy&&config.server?.hmr===false)throw Error('Este proxy requiere HMR')
 return {...config,plugins:[guard,...(config.plugins??[])],server:{
  ...config.server,host,port,strictPort:true,https:false,open:false,middlewareMode:false,
  allowedHosts,cors:{origin:origins},hmr:config.server?.hmr===false?false:true,
  ws:proxy?{host:proxy.domain,clientPort:proxy.port,protocol:'ws'}:{}
 }}
}
"#;

pub(super) fn health_path(secret: &str) -> String {
    format!("/__kubo/{}", digest(secret))
}
pub(super) fn healthy(port: u16, secret: &str) -> bool {
    fn check(port: u16, secret: &str) -> std::io::Result<bool> {
        let timeout = Duration::from_millis(400);
        let mut socket = TcpStream::connect_timeout(&([127, 0, 0, 1], port).into(), timeout)?;
        socket.set_write_timeout(Some(timeout))?;
        write!(
            socket,
            "GET {} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n",
            health_path(secret)
        )?;
        let until = Instant::now() + timeout;
        let mut bytes = Vec::new();
        while bytes.len() < 8192 && Instant::now() < until {
            socket.set_read_timeout(Some(timeout))?;
            let mut chunk = [0; 1024];
            let n = socket.read(&mut chunk)?;
            if n == 0 {
                break;
            }
            bytes.extend_from_slice(&chunk[..n]);
            if let Some((headers, _)) = String::from_utf8_lossy(&bytes).split_once("\r\n\r\n") {
                return Ok(headers.starts_with("HTTP/1.1 204 ")
                    && headers.lines().any(|line| {
                        line.split_once(':').is_some_and(|(name, value)| {
                            name.eq_ignore_ascii_case("x-kubo-instance") && value.trim() == secret
                        })
                    }));
            }
        }
        Ok(false)
    }
    check(port, secret).unwrap_or(false)
}
#[cfg(not(unix))]
pub fn run_mode() -> Option<i32> {
    None
}
#[cfg(not(unix))]
pub(super) fn launch(_: &Path, _: &Path, _: Plan, _: &Logs) -> Result<Running, String> {
    Err("Plataforma incompatible.".into())
}

#[cfg(unix)]
pub(super) use unix::launch;
#[cfg(unix)]
pub use unix::run_mode;
#[cfg(unix)]
mod unix {
    use super::*;
    use std::{
        io::{BufRead, BufReader},
        os::unix::process::CommandExt,
        process::{Command, Stdio},
        sync::mpsc,
        thread,
    };
    const MODE: &str = "--kubo-project-supervisor";
    const LIMIT: u64 = 65536;
    #[derive(Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Request {
        private: PathBuf,
        folder: PathBuf,
        id: String,
        input: RuntimeInput,
        revision: String,
        secret: String,
    }
    pub fn run_mode() -> Option<i32> {
        (std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new(MODE))).then(run)
    }
    fn run() -> i32 {
        match supervise() {
            Ok(()) => 0,
            Err(e) => {
                let _ = writeln!(std::io::stderr(), "{e}");
                1
            }
        }
    }
    #[cfg(test)]
    #[test]
    #[ignore = "Punto de entrada del supervisor de prueba"]
    fn supervisor_entry() {
        if std::env::var_os("KUBO_RUNTIME_TEST").is_some() {
            std::process::exit(run())
        }
    }
    fn drain(mut reader: impl Read + Send + 'static, logs: Logs) -> Result<(), String> {
        thread::Builder::new()
            .spawn(move || {
                let mut chunk = [0; 4096];
                while let Ok(n) = reader.read(&mut chunk) {
                    if n == 0 {
                        break;
                    }
                    let Ok(mut buf) = logs.lock() else { break };
                    let excess = (buf.len() + n).saturating_sub(LOG_LIMIT);
                    buf.drain(..excess);
                    buf.extend(&chunk[..n]);
                }
            })
            .map(|_| ())
            .map_err(err)
    }
    pub(in crate::project_runtime) fn launch(
        private: &Path,
        folder: &Path,
        plan: Plan,
        logs: &Logs,
    ) -> Result<Running, String> {
        let mut random = [0; 32];
        getrandom::fill(&mut random).map_err(err)?;
        let secret = digest(random);
        let request = Request {
            private: private.into(),
            folder: folder.into(),
            id: plan.project_id,
            input: plan.input,
            revision: plan.revision,
            secret: secret.clone(),
        };
        let mut bytes = serde_json::to_vec(&request).map_err(err)?;
        bytes.push(b'\n');
        if bytes.len() as u64 > LIMIT {
            return Err("Receta demasiado extensa.".into());
        }
        let mut cmd = Command::new(std::env::current_exe().map_err(err)?);
        cmd.env_clear();
        for key in ["HOME", "PATH", "TMPDIR"] {
            if let Some(value) = std::env::var_os(key) {
                cmd.env(key, value);
            }
        }
        #[cfg(not(test))]
        cmd.arg(MODE);
        #[cfg(test)]
        cmd.args([
            "--exact",
            "project_runtime::supervisor::unix::supervisor_entry",
            "--ignored",
            "--nocapture",
        ])
        .env("KUBO_RUNTIME_TEST", "1");
        let mut child = cmd
            .process_group(0)
            .current_dir("/")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(err)?;
        let result = (|| {
            drain(child.stdout.take().ok_or("Falta salida.")?, logs.clone())?;
            drain(
                child.stderr.take().ok_or("Falta salida de errores.")?,
                logs.clone(),
            )?;
            child
                .stdin
                .as_mut()
                .ok_or("Falta la concesión de vida.")?
                .write_all(&bytes)
                .map_err(err)
        })();
        if let Err(e) = result {
            drop(child.stdin.take());
            let _ = child.wait();
            return Err(e);
        }
        Ok(Running {
            child,
            started: Instant::now(),
            secret,
            stopping: None,
            ready_once: false,
        })
    }
    fn supervise() -> Result<(), String> {
        if unsafe { libc::geteuid() } == 0 {
            return Err("Kubo no ejecuta proyectos como root.".into());
        }
        let mut reader = BufReader::new(std::io::stdin());
        let mut bytes = Vec::new();
        reader
            .by_ref()
            .take(LIMIT)
            .read_until(b'\n', &mut bytes)
            .map_err(err)?;
        if bytes.last() != Some(&b'\n') {
            return Err("Receta incompleta.".into());
        }
        let r: Request = serde_json::from_slice(&bytes).map_err(err)?;
        if r.folder.canonicalize().map_err(err)? != r.folder
            || r.private.canonicalize().map_err(err)? != r.private
            || r.private.file_name() != Some(std::ffi::OsStr::new(&digest(&r.id)))
        {
            return Err("La ruta o el adaptador cambiaron.".into());
        }
        let guard = registry_lock(&r.private)?;
        let marker = r.private.join("active");
        if marker.try_exists().map_err(err)? {
            return Err("Hay otra ejecución pendiente de cierre.".into());
        }
        let plan = manifest::plan(&r.private, &r.id, &r.folder, r.input)?;
        if plan.revision != r.revision {
            return Err("La receta cambió antes de ejecutar npm.".into());
        }
        manifest::verify_versions(&plan)?;
        if manifest::plan(&r.private, &r.id, &r.folder, plan.input.clone())? != plan {
            return Err("La receta cambió durante la comprobación del proveedor.".into());
        }
        let node_dir = Path::new(&plan.node)
            .parent()
            .ok_or("Ruta de Node inválida.")?;
        let path = std::env::join_paths([node_dir, Path::new("/usr/bin"), Path::new("/bin")])
            .map_err(err)?;
        let config = serde_json::json!({"port":plan.input.port,"proxy":plan.input.proxy,"path":health_path(&r.secret),"secret":r.secret});
        let mut cmd = Command::new(&plan.node);
        cmd.args(&plan.argv[1..])
            .process_group(0)
            .current_dir(&r.folder)
            .env_clear()
            .env("PATH", path)
            .env("KUBO_VITE", config.to_string())
            .env("npm_config_update_notifier", "false")
            .env("npm_config_logs_max", "0")
            .stdin(Stdio::null())
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit());
        for key in ["HOME", "TMPDIR"] {
            if let Some(value) = std::env::var_os(key) {
                cmd.env(key, value);
            }
        }
        let (tx, rx) = mpsc::channel();
        thread::Builder::new()
            .spawn(move || {
                let _ = reader.read(&mut [0]);
                let _ = tx.send(());
            })
            .map_err(err)?;
        if !matches!(rx.try_recv(), Err(mpsc::TryRecvError::Empty)) {
            return Ok(());
        }
        store(&r.private.join("vite.mjs"), WRAPPER.as_bytes())?;
        store(
            &r.private.join("recipe.json"),
            &serde_json::to_vec(&plan).map_err(err)?,
        )?;
        if manifest::read(&r.private.join("vite.mjs"), 1 << 20)?.as_deref()
            != Some(WRAPPER.as_bytes())
        {
            return Err("El adaptador cambió.".into());
        }
        // El bloqueo dura lo que viva el supervisor; npm no hereda el descriptor.
        let mut lease = fs::File::create_new(&marker).map_err(err)?;
        lease.lock().map_err(err)?;
        write!(lease, "{}", plan.input.port).map_err(err)?;
        drop(guard);
        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                fs::remove_file(marker).map_err(err)?;
                return Err(err(e));
            }
        };
        let group = child.id() as libc::pid_t;
        while alive(group)
            && matches!(
                rx.recv_timeout(Duration::from_millis(50)),
                Err(mpsc::RecvTimeoutError::Timeout)
            )
        {}
        // WNOWAIT retains the leader, even after npm exits. Never signal this number
        // after reaping it. Workers can outlive npm and still belong to the group.
        unsafe {
            libc::kill(-group, libc::SIGTERM);
        }
        let until = Instant::now() + Duration::from_secs(10);
        while Instant::now() < until && (alive(group) || workers_remain(group)) {
            thread::sleep(Duration::from_millis(30))
        }
        unsafe {
            libc::kill(-group, libc::SIGKILL);
        }
        let until = Instant::now() + Duration::from_secs(5);
        while Instant::now() < until {
            if child.try_wait().map_err(err)?.is_some()
                && unsafe { libc::kill(-group, 0) } == -1
                && std::io::Error::last_os_error().raw_os_error() == Some(libc::ESRCH)
            {
                return fs::remove_file(marker).map_err(err);
            }
            thread::sleep(Duration::from_millis(30))
        }
        Err("No se confirmó la salida del grupo de Vite.".into())
    }
    // El líder se conserva sin recolectar hasta la última señal. Puede ser zombi
    // mientras sus trabajadores aún están guardando datos tras SIGTERM.
    #[cfg(target_os = "macos")]
    fn workers_remain(group: libc::pid_t) -> bool {
        let mut pids = [0 as libc::pid_t; 8];
        let count = unsafe {
            libc::proc_listpgrppids(
                group,
                pids.as_mut_ptr().cast(),
                std::mem::size_of_val(&pids) as i32,
            )
        };
        count < 0 || pids.iter().any(|&pid| pid > 0 && pid != group)
    }
    #[cfg(target_os = "linux")]
    fn workers_remain(group: libc::pid_t) -> bool {
        let Ok(entries) = fs::read_dir("/proc") else {
            return true;
        };
        entries
            .flatten()
            .filter_map(|entry| entry.file_name().to_str()?.parse::<libc::pid_t>().ok())
            .any(|pid| pid != group && unsafe { libc::getpgid(pid) } == group)
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    fn workers_remain(_: libc::pid_t) -> bool {
        true
    }
    fn alive(pid: libc::pid_t) -> bool {
        let mut info = std::mem::MaybeUninit::<libc::siginfo_t>::zeroed();
        let result = unsafe {
            libc::waitid(
                libc::P_PID,
                pid as libc::id_t,
                info.as_mut_ptr(),
                libc::WEXITED | libc::WNOHANG | libc::WNOWAIT,
            )
        };
        result == 0 && unsafe { info.assume_init().si_pid() } == 0
    }
}
