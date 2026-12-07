use super::*;
use crate::{
    domains::{DomainInput, DomainManager},
    probe,
};
use std::collections::HashMap;
use std::fs;
use std::net::TcpListener;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use std::time::{Duration, Instant};
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Registry {
    version: u8,
    instances: Vec<Config>,
}
pub struct Manager {
    root: PathBuf,
    _lease: crate::services::storage::Lease,
    closing: AtomicBool,
    operation: Mutex<()>,
    statuses: Mutex<Vec<Status>>,
    running: Mutex<HashMap<String, supervisor::Running>>,
    apache: Mutex<HashMap<String, Arc<DomainManager>>>,
    logs: Mutex<HashMap<String, String>>,
}
impl Manager {
    pub fn new(root: PathBuf) -> Result<Self, String> {
        if cfg!(windows) {
            return Err("Los servicios propios todavía no están disponibles en Windows.".into());
        }
        let parent = root
            .parent()
            .ok_or("Ruta inválida.")?
            .canonicalize()
            .map_err(error)?;
        let root = parent.join(root.file_name().ok_or("Ruta inválida.")?);
        directory(&root)?;
        let marker = root.join("owner");
        if !marker.exists() {
            if fs::read_dir(&root).map_err(error)?.next().is_some() {
                return Err("No se puede adoptar un directorio existente.".into());
            }
            write(&marker, b"kubo-services-v1")?;
        }
        if read(&marker)? != b"kubo-services-v1" {
            return Err("Directorio ajeno a Kubo.".into());
        }
        let registry_lease = lease(&root)?;
        let registry = root.join("registry.json");
        let configs = if fs::symlink_metadata(&registry).is_ok() {
            let r: Registry = serde_json::from_slice(&read(&registry)?).map_err(error)?;
            if r.version != 1 || r.instances.len() > 16 {
                return Err("Registro incompatible.".into());
            }
            r.instances
        } else {
            Vec::new()
        };
        let manager = Self {
            root,
            _lease: registry_lease,
            closing: AtomicBool::new(false),
            operation: Mutex::new(()),
            statuses: Mutex::new(Vec::new()),
            running: Mutex::new(HashMap::new()),
            apache: Mutex::new(HashMap::new()),
            logs: Mutex::new(HashMap::new()),
        };
        for c in configs {
            validate(&c)?;
            let f = folder(&manager.root, &c.id)?;
            let stored = config(&manager.root, &c.id)?;
            if serde_json::to_vec(&c).map_err(error)?
                != serde_json::to_vec(&stored).map_err(error)?
            {
                return Err("El registro y la instancia no coinciden.".into());
            }
            if manager
                .statuses
                .lock()
                .unwrap()
                .iter()
                .any(|s| s.config.id == c.id || s.config.port == c.port)
            {
                return Err("Registro duplicado.".into());
            }
            if c.kind == Kind::Apache {
                manager.apache.lock().unwrap().insert(
                    c.id.clone(),
                    Arc::new(DomainManager::with_components(
                        f.join("apache"),
                        manager.root.parent().unwrap().join("components"),
                    )?),
                );
            }
            let ready = regular(&f.join("ready")).is_ok();
            manager.statuses.lock().unwrap().push(Status {
                config: c,
                state: if ready { "stopped" } else { "error" }.into(),
                healthy: false,
                error: (!ready).then(|| {
                    "Preparación incompleta; crea otra instancia. Los archivos se conservaron."
                        .into()
                }),
                url: None,
            });
        }
        Ok(manager)
    }
    pub fn providers(&self) -> Vec<providers::Provider> {
        providers::for_root(&self.root)
    }
    fn open(&self) -> Result<(), String> {
        if self.closing.load(Ordering::SeqCst) {
            Err("Kubo está cerrando sus servicios.".into())
        } else {
            Ok(())
        }
    }
    fn state(&self, id: &str, state: &str, healthy: bool, error: Option<String>) {
        if let Some(s) = self
            .statuses
            .lock()
            .unwrap()
            .iter_mut()
            .find(|s| s.config.id == id)
        {
            s.state = state.into();
            s.healthy = healthy;
            s.error = error;
        }
    }
    fn saved(&self) -> Result<(), String> {
        let configs = self
            .statuses
            .lock()
            .unwrap()
            .iter()
            .map(|s| s.config.clone())
            .collect();
        write(
            &self.root.join("registry.json"),
            &serde_json::to_vec(&Registry {
                version: 1,
                instances: configs,
            })
            .map_err(error)?,
        )
    }
    pub fn list(&self) -> Result<Vec<Status>, String> {
        let mut failed = Vec::new();
        {
            let mut runs = self.running.lock().unwrap();
            for (id, r) in runs.iter_mut() {
                if !matches!(r.child.try_wait(), Ok(None)) {
                    failed.push(id.clone());
                }
            }
        }
        for id in failed {
            let active = self
                .statuses
                .lock()
                .unwrap()
                .iter()
                .any(|s| s.config.id == id && s.state == "running");
            if active {
                self.state(
                    &id,
                    "error",
                    false,
                    Some("El proceso terminó. Revisa los logs antes de reiniciarlo.".into()),
                );
            }
        }
        let apache: Vec<_> = self
            .apache
            .lock()
            .unwrap()
            .iter()
            .map(|(id, dm)| (id.clone(), dm.clone()))
            .collect();
        for (id, dm) in apache {
            if dm.try_process_alive(&format!("kubo-{id}.localhost")) == Some(false) {
                let mut statuses = self.statuses.lock().unwrap();
                if let Some(s) = statuses
                    .iter_mut()
                    .find(|s| s.config.id == id && s.state == "running")
                {
                    s.state = "error".into();
                    s.healthy = false;
                    s.error = Some("Apache terminó; revisa sus logs.".into());
                }
            }
        }
        Ok(self.statuses.lock().unwrap().clone())
    }
    pub fn provision(&self, input: Input) -> Result<Status, String> {
        self.provision_cancellable(input, &AtomicBool::new(false))
    }
    pub(crate) fn provision_cancellable(
        &self,
        input: Input,
        cancel: &AtomicBool,
    ) -> Result<Status, String> {
        let _gate = self
            .operation
            .try_lock()
            .map_err(|_| "Hay otra operación de servicios en curso.")?;
        self.open()?;
        let provider = providers::resolve_for(&self.root, &input.provider_id)?;
        let mut bytes = [0; 16];
        getrandom::fill(&mut bytes).map_err(error)?;
        let id = bytes.iter().map(|b| format!("{b:02x}")).collect::<String>();
        let c = Config {
            id: id.clone(),
            name: input.name.trim().into(),
            provider_id: provider.id,
            kind: provider.kind,
            port: input.port,
            user: if provider.kind == Kind::Postgres {
                providers::username()?
            } else if provider.kind == Kind::Mysql {
                "root".into()
            } else {
                String::new()
            },
            major: provider.major,
        };
        validate(&c)?;
        if c.kind != Kind::Apache
            && (input.password.len() < 8
                || input.password.len() > 1024
                || input.password.contains(['\0', '\r', '\n']))
        {
            return Err("Usa una contraseña de 8–1024 bytes, sin saltos de línea.".into());
        }
        {
            let s = self.statuses.lock().unwrap();
            if s.len() >= 16 || s.iter().any(|s| s.config.port == c.port) {
                return Err("Límite de 16 instancias o puerto ya asignado.".into());
            }
        }
        let f = self.root.join(&id);
        directory(&f)?;
        write(&f.join("owner"), b"kubo-service-v1")?;
        write(
            &f.join("config.json"),
            &serde_json::to_vec(&c).map_err(error)?,
        )?;
        self.statuses.lock().unwrap().push(Status {
            config: c.clone(),
            state: "preparing".into(),
            healthy: false,
            error: None,
            url: (c.kind == Kind::Apache).then(|| format!("http://kubo-{id}.localhost:{}", c.port)),
        });
        self.saved()?;
        let prepared: Result<(), String> = (|| {
            if c.kind == Kind::Postgres {
                self.spawn(&id, true, input.password)?;
                let deadline = Instant::now() + Duration::from_secs(45);
                loop {
                    self.open()?;
                    if cancel.load(Ordering::SeqCst) {
                        return Err("Preparación cancelada.".into());
                    }
                    let done = self
                        .running
                        .lock()
                        .unwrap()
                        .get_mut(&id)
                        .is_none_or(|r| !matches!(r.child.try_wait(), Ok(None)));
                    if done {
                        break;
                    }
                    if Instant::now() > deadline {
                        return Err("La inicialización superó el tiempo máximo.".into());
                    }
                    std::thread::sleep(Duration::from_millis(50));
                }
                self.stop_pg(&id);
                regular(&f.join("ready")).map_err(|_|"No se completó initdb. Se conservaron los archivos; crea una nueva instancia.".to_owned())?;
                self.pg_config(&c)?;
            } else if c.kind == Kind::Mysql {
                self.spawn(&id, true, String::new())?;
                let deadline = Instant::now() + Duration::from_secs(90);
                loop {
                    self.open()?;
                    if cancel.load(Ordering::SeqCst) {
                        return Err("Preparación cancelada.".into());
                    }
                    let done = self
                        .running
                        .lock()
                        .unwrap()
                        .get_mut(&id)
                        .is_none_or(|r| !matches!(r.child.try_wait(), Ok(None)));
                    if done {
                        break;
                    }
                    if Instant::now() > deadline {
                        return Err("MySQL superó el tiempo de inicialización.".into());
                    }
                    std::thread::sleep(Duration::from_millis(50));
                }
                self.stop_pg(&id);
                regular(&f.join("initialized")).map_err(|_| {
                    format!(
                        "No se completó la inicialización MySQL. {}",
                        self.logs(&id).unwrap_or_default()
                    )
                })?;
                {
                    let mut running = self.running.lock().unwrap();
                    self.open()?;
                    running.insert(id.clone(), supervisor::Running::bootstrap(&self.root, &id)?);
                }
                let result = super::mysql::setup(&self.root, &c, &input.password, cancel);
                self.stop_pg(&id);
                if let Err(e) = result {
                    if e == "MySQL no completó el arranque privado de preparación." {
                        return Err(format!("{e} {}", self.logs(&id).unwrap_or_default()));
                    }
                    return Err(e);
                }
                write(&f.join("ready"), b"initialized-v1")?;
            } else {
                let www = f.join("www");
                directory(&www)?;
                write(
                    &www.join("index.php"),
                    b"<?php header('Content-Type: text/plain'); echo 'Kubo: Apache/PHP listo';",
                )?;
                let dm = Arc::new(DomainManager::with_components(
                    f.join("apache"),
                    self.root.parent().unwrap().join("components"),
                )?);
                dm.create(DomainInput {
                    domain: format!("kubo-{id}.localhost"),
                    project_path: www.to_string_lossy().into_owned(),
                    port: c.port,
                    provider_id: c.provider_id.clone(),
                    target: crate::domains::DomainTarget::Php,
                })?;
                self.apache.lock().unwrap().insert(id.clone(), dm);
                write(&f.join("ready"), b"initialized-v1")?;
            }
            self.open()?;
            if cancel.load(Ordering::SeqCst) {
                return Err("Preparación cancelada.".into());
            }
            Ok(())
        })();
        if let Err(e) = prepared {
            self.stop_pg(&id);
            self.state(&id, "error", false, Some(e.clone()));
            return Err(e);
        }
        self.state(&id, "stopped", false, None);
        Ok(self
            .statuses
            .lock()
            .unwrap()
            .iter()
            .find(|s| s.config.id == id)
            .unwrap()
            .clone())
    }
    fn pg_config(&self, c: &Config) -> Result<(), String> {
        let f = folder(&self.root, &c.id)?;
        write(
            &f.join("postgresql.conf"),
            b"# Kubo: private instance; no inherited config\n",
        )?;
        write(
            &f.join("pg_hba.conf"),
            b"local all all peer\nhost all all 127.0.0.1/32 scram-sha-256\n",
        )
    }
    fn spawn(&self, id: &str, initialize: bool, password: String) -> Result<(), String> {
        let mut runs = self.running.lock().unwrap();
        self.open()?;
        if runs.contains_key(id) {
            return Err("Ya hay un proceso propio para esta instancia.".into());
        }
        runs.insert(
            id.into(),
            supervisor::Running::spawn(&self.root, id, initialize, password)?,
        );
        Ok(())
    }
    fn stop_pg(&self, id: &str) {
        let run = self.running.lock().unwrap().remove(id);
        if let Some(mut r) = run {
            r.stop();
            let text = String::from_utf8_lossy(
                &r.logs.lock().unwrap().iter().copied().collect::<Vec<_>>(),
            )
            .into_owned();
            self.logs.lock().unwrap().insert(id.into(), text);
        }
    }
    fn start(&self, c: &Config) -> Result<(), String> {
        self.open()?;
        let f = folder(&self.root, &c.id)?;
        regular(&f.join("ready"))?;
        let p = providers::resolve_for(&self.root, &c.provider_id)?;
        if p.major != c.major {
            return Err("Cambió la versión mayor. Se requiere migración manual; Kubo no altera estos datos.".into());
        }
        let running = self
            .statuses
            .lock()
            .unwrap()
            .iter()
            .any(|s| s.config.id == c.id && s.state == "running");
        if running {
            return Ok(());
        }
        let _port = TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, c.port))
            .map_err(|_| format!("El puerto 127.0.0.1:{} está ocupado. Libéralo desde su aplicación o prepara otra instancia; no se modificó su propietario.",c.port))?;
        drop(_port);
        self.state(&c.id, "starting", false, None);
        if c.kind == Kind::Apache {
            let dm = self
                .apache
                .lock()
                .unwrap()
                .get(&c.id)
                .cloned()
                .ok_or("Instancia Apache incompleta.")?;
            let s = dm.start(&format!("kubo-{}.localhost", c.id))?;
            if s.state != "php_ready" {
                return Err(s.error.unwrap_or("No se confirmó PHP.".into()));
            }
            if self.open().is_err() {
                dm.shutdown();
                return self.open();
            }
        } else {
            self.stop_pg(&c.id);
            if c.kind == Kind::Postgres {
                self.pg_config(c)?;
            }
            self.spawn(&c.id, false, String::new())?;
            let deadline = Instant::now() + Duration::from_secs(15);
            loop {
                self.open()?;
                let alive = self
                    .running
                    .lock()
                    .unwrap()
                    .get_mut(&c.id)
                    .is_some_and(|r| matches!(r.child.try_wait(), Ok(None)));
                if !alive {
                    return Err("PostgreSQL terminó durante el arranque; revisa los logs.".into());
                }
                if if c.kind == Kind::Mysql {
                    super::mysql::health(&self.root, c)?
                } else {
                    self.health(c, &p)?
                } {
                    break;
                }
                if Instant::now() > deadline {
                    return Err("No se confirmó la salud de PostgreSQL.".into());
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        }
        self.state(&c.id, "running", true, None);
        Ok(())
    }
    fn health(&self, c: &Config, p: &providers::Provider) -> Result<bool, String> {
        let sock = socket(&self.root, &c.id)?;
        let Some(sock) = sock.to_str() else {
            return Err("Ruta inválida.".into());
        };
        let output = probe::run(
            &p.bin.join("psql"),
            &[
                "-X",
                "-w",
                "-h",
                sock,
                "-p",
                &c.port.to_string(),
                "-U",
                &c.user,
                "-d",
                "postgres",
                "-At",
                "-c",
                "SELECT current_setting('data_directory')",
            ],
            Duration::from_secs(2),
        );
        Ok(output.is_ok_and(|o| {
            o.code == Some(0) && Path::new(o.stdout.trim()) == self.root.join(&c.id).join("data")
        }))
    }
    fn stop(&self, c: &Config) -> Result<(), String> {
        self.state(&c.id, "stopping", false, None);
        if c.kind != Kind::Apache {
            self.stop_pg(&c.id)
        } else if let Some(dm) = self.apache.lock().unwrap().get(&c.id) {
            dm.stop(&format!("kubo-{}.localhost", c.id))?;
        }
        if regular(&folder(&self.root, &c.id)?.join("ready")).is_err() {
            self.state(
                &c.id,
                "error",
                false,
                Some(
                    "Preparación incompleta; crea otra instancia. Los archivos se conservaron."
                        .into(),
                ),
            );
        } else {
            self.state(&c.id, "stopped", false, None);
        }
        Ok(())
    }
    pub fn action(&self, id: Option<&str>, action: Action) -> Result<Vec<ActionResult>, String> {
        let _gate = self
            .operation
            .try_lock()
            .map_err(|_| "Hay otra operación de servicios en curso.")?;
        self.open()?;
        self.list()?;
        let configs: Vec<_> = self
            .statuses
            .lock()
            .unwrap()
            .iter()
            .filter(|s| id.is_none_or(|id| s.config.id == id))
            .map(|s| s.config.clone())
            .collect();
        if id.is_some() && configs.is_empty() {
            return Err("Instancia no registrada.".into());
        }
        let mut results = Vec::new();
        for c in configs {
            let result = (|| {
                self.open()?;
                if action != Action::Start {
                    self.stop(&c)?
                }
                if action != Action::Stop {
                    self.start(&c)?
                }
                Ok::<_, String>(())
            })();
            if let Err(e) = &result {
                self.stop_pg(&c.id);
                self.state(&c.id, "error", false, Some(e.clone()));
            }
            results.push(ActionResult {
                id: c.id,
                error: result.err(),
            });
        }
        Ok(results)
    }
    pub fn open_site(&self, id: &str) -> Result<(), String> {
        self.open()?;
        let s = self
            .list()?
            .into_iter()
            .find(|s| s.config.id == id)
            .ok_or("Instancia no registrada.")?;
        if s.config.kind != Kind::Apache || s.state != "running" || !s.healthy {
            return Err("Inicia y comprueba la instancia Apache antes de abrir su sitio.".into());
        }
        let c = config(&self.root, id)?;
        #[cfg(target_os = "macos")]
        let opener = "/usr/bin/open";
        #[cfg(not(target_os = "macos"))]
        let opener = "/usr/bin/xdg-open";
        let url = format!("http://kubo-{}.localhost:{}", c.id, c.port);
        let mut child = std::process::Command::new(opener)
            .arg(url)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .map_err(|_| "No se pudo abrir el navegador del sistema.".to_owned())?;
        std::thread::spawn(move || {
            let _ = child.wait();
        });
        Ok(())
    }
    pub fn verify_credentials(&self, id: &str, password: &str) -> Result<(), String> {
        let c = self
            .statuses
            .lock()
            .unwrap()
            .iter()
            .find(|s| s.config.id == id && s.state == "running")
            .map(|s| s.config.clone())
            .ok_or("Inicia la instancia antes de verificarla.")?;
        if c.kind == Kind::Mysql {
            return super::mysql::verify_admin(&self.root, &c, password);
        }
        if c.kind == Kind::Apache {
            return Ok(());
        }
        let expected = std::fs::canonicalize(self.root.join(&c.id).join("data")).map_err(error)?;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(error)?;
        runtime.block_on(async {
            tokio::time::timeout(Duration::from_secs(5), async {
                let mut config = tokio_postgres::Config::new();
                config
                    .host("127.0.0.1")
                    .port(c.port)
                    .dbname("postgres")
                    .user(&c.user)
                    .password(password)
                    .connect_timeout(Duration::from_secs(3));
                let (client, connection) = config
                    .connect(tokio_postgres::NoTls)
                    .await
                    .map_err(|_| "No se verificó la contraseña PostgreSQL elegida.".to_owned())?;
                let task = tokio::spawn(connection);
                let result = client
                    .query_one("SELECT current_setting('data_directory')", &[])
                    .await
                    .map_err(|_| "No se verificó el datadir PostgreSQL propio.".to_owned());
                drop(client);
                let _ = task.await;
                let data: String = result?.get(0);
                if std::fs::canonicalize(data).ok() != Some(expected) {
                    return Err("La conexión no pertenece a la instancia propia.".into());
                }
                Ok(())
            })
            .await
            .map_err(|_| "Se agotó el tiempo para verificar PostgreSQL.".to_owned())?
        })
    }
    pub fn logs(&self, id: &str) -> Result<String, String> {
        let c = self
            .statuses
            .lock()
            .unwrap()
            .iter()
            .find(|s| s.config.id == id)
            .map(|s| s.config.clone())
            .ok_or("Instancia no registrada.")?;
        if c.kind == Kind::Apache {
            return self
                .apache
                .lock()
                .unwrap()
                .get(id)
                .ok_or("Instancia incompleta.")?
                .logs(&format!("kubo-{id}.localhost"));
        }
        if let Some(r) = self.running.lock().unwrap().get(id) {
            return Ok(String::from_utf8_lossy(
                &r.logs.lock().unwrap().iter().copied().collect::<Vec<_>>(),
            )
            .into_owned());
        }
        Ok(self
            .logs
            .lock()
            .unwrap()
            .get(id)
            .cloned()
            .unwrap_or_default())
    }
    pub fn shutdown(&self) {
        self.closing.store(true, Ordering::SeqCst);
        // Taking the handles closes all leases, including an initdb in progress.
        let mut runs = std::mem::take(&mut *self.running.lock().unwrap());
        for run in runs.values_mut() {
            drop(run.child.stdin.take());
        }
        drop(runs);
        let _gate = self.operation.lock().unwrap();
        for dm in self.apache.lock().unwrap().values() {
            dm.shutdown();
        }
    }
}
impl Drop for Manager {
    fn drop(&mut self) {
        self.shutdown();
    }
}
