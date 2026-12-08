use super::*;
use std::{net::TcpListener, os::unix::fs::symlink};

fn fixture() -> (tempfile::TempDir, Project, Manager) {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().join("mi proyecto");
    fs::create_dir(&dir).unwrap();
    fs::write(dir.join("package.json"),r#"{"scripts":{"dev":"vite","shell":"vite && echo x","prestart":"x","start":"vite","wrap":"npx vite","flags":"vite --host"},"devDependencies":{"vite":"8"}}"#).unwrap();
    let project = Project {
        id: "fixture".into(),
        path: dir.display().to_string(),
        name: "test".into(),
        technology: String::new(),
        notes: String::new(),
        start_command: "never execute".into(),
    };
    let manager = Manager::new(temp.path().join("private data")).unwrap();
    (temp, project, manager)
}
#[test]
fn scripts_and_limits() {
    let (_temp, p, _) = fixture();
    let dir = Path::new(&p.path);
    let views = manifest::scripts(dir).unwrap();
    assert_eq!(
        views
            .iter()
            .filter(|s| s.supported)
            .map(|s| s.name.as_str())
            .collect::<Vec<_>>(),
        ["dev"]
    );
    fs::write(dir.join("package.json"), vec![b' '; 1_048_577]).unwrap();
    assert!(manifest::scripts(dir).is_err());
    let many = (0..129)
        .map(|i| (i.to_string(), "vite"))
        .collect::<std::collections::BTreeMap<_, _>>();
    fs::write(
        dir.join("package.json"),
        serde_json::json!({"scripts":many}).to_string(),
    )
    .unwrap();
    assert!(manifest::scripts(dir).is_err());
}
#[test]
#[ignore = "Requiere Node >=22.12, npm y Vite 8 locales"]
fn real_vite() {
    let (_temp, p, m) = fixture();
    let dir = Path::new(&p.path);
    link_vite(dir);
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let input = RuntimeInput {
        script: "dev".into(),
        provider_id: m.inspect(&p).unwrap().providers[0].id.clone(),
        port: listener.local_addr().unwrap().port(),
        proxy: None,
    };
    let plan = m.preview(&p, input.clone()).unwrap();
    assert_eq!(plan, m.preview(&p, input.clone()).unwrap());
    assert!(m.start(&p, input.clone(), &plan.revision).is_err());
    assert!(listener.local_addr().is_ok());
    drop(listener);
    fs::write(dir.join("package-lock.json"), "{}").unwrap();
    assert!(m.start(&p, input.clone(), &plan.revision).is_err());
    fs::write(
        dir.join("vite.config.mjs"),
        "export default {server:{host:'0.0.0.0',headers:{'X-Original':'yes'}}}",
    )
    .unwrap();
    let plan = m.preview(&p, input.clone()).unwrap();
    let mut previous = None;
    for _ in 0..2 {
        m.start(&p, input.clone(), &plan.revision).unwrap();
        wait_ready(&m, &p.id);
        let generation = m.generation(&p.id).unwrap();
        assert!(generation.is_some() && generation != previous);
        previous = generation;
        let host = format!("127.0.0.1:{}", input.port);
        let response = request(
            input.port,
            &host,
            "Connection: close\r\nAccept: text/html\r\n",
        );
        assert!(response.contains("x-original: yes"), "{response}");
        assert!(
            request(input.port, "other.invalid", "Connection: close\r\n")
                .starts_with("http/1.1 403")
        );
        let ws=request(input.port,&host,"Connection: Upgrade\r\nUpgrade: websocket\r\nSec-WebSocket-Version: 13\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Protocol: vite-hmr\r\n");
        assert!(
            ws.starts_with("http/1.1 101") && ws.contains("sec-websocket-protocol: vite-hmr"),
            "{ws}"
        );
        assert_eq!(m.stop(&p.id).unwrap().state, "stopped");
        assert!(m.generation(&p.id).unwrap().is_none());
        assert!(TcpListener::bind(("127.0.0.1", input.port)).is_ok());
    }
    fs::write(
        dir.join("vite.config.mjs"),
        "throw Error('salida esperada')",
    )
    .unwrap();
    assert!(m.start(&p, input.clone(), &plan.revision).is_err());
    let changed = m.preview(&p, input.clone()).unwrap();
    m.start(&p, input, &changed.revision).unwrap();
    let deadline = Instant::now() + Duration::from_secs(20);
    while m.status(&p.id).unwrap().state != "error" {
        assert!(Instant::now() < deadline, "{}", m.logs(&p.id).unwrap());
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(m.status(&p.id).unwrap().url.is_none());
}
fn link_vite(dir: &Path) {
    let base = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("node_modules/vite")
        .canonicalize()
        .expect("Instala las dependencias de Kubo antes de esta prueba");
    fs::create_dir_all(dir.join("node_modules/.bin")).unwrap();
    symlink(&base, dir.join("node_modules/vite")).unwrap();
    symlink(base.join("bin/vite.js"), dir.join("node_modules/.bin/vite")).unwrap();
    fs::write(dir.join("index.html"), "<p>fixture</p>").unwrap();
}
fn wait_ready(m: &Manager, id: &str) {
    let until = Instant::now() + Duration::from_secs(25);
    loop {
        let s = m.status(id).unwrap();
        if s.state == "ready" {
            return;
        }
        assert!(
            s.state == "starting" && Instant::now() < until,
            "{s:?} {}",
            m.logs(id).unwrap()
        );
        std::thread::sleep(Duration::from_millis(80))
    }
}

fn request(port: u16, host: &str, extra: &str) -> String {
    let mut socket = TcpStream::connect(("127.0.0.1", port)).unwrap();
    socket
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    write!(socket, "GET / HTTP/1.1\r\nHost: {host}\r\n{extra}\r\n").unwrap();
    let mut bytes = Vec::new();
    while !bytes.windows(4).any(|w| w == b"\r\n\r\n") {
        let mut chunk = [0; 4096];
        let n = socket.read(&mut chunk).unwrap();
        if n == 0 {
            break;
        }
        bytes.extend_from_slice(&chunk[..n])
    }
    String::from_utf8_lossy(&bytes).to_lowercase()
}

#[test]
fn foreign_http_never_proves_ownership() {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let worker = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let _ = stream.read(&mut [0; 1024]);
        stream
            .write_all(b"HTTP/1.1 204 No Content\r\nX-Kubo-Instance: foreign\r\n\r\n")
            .unwrap();
    });
    assert!(!supervisor::healthy(port, "mine"));
    worker.join().unwrap();
}

#[test]
fn stale_marker_is_uncertain_without_adoption() {
    let (_temp, p, m) = fixture();
    let dir = m.root.join(digest(&p.id));
    private_dir(&dir).unwrap();
    fs::write(dir.join("active"), "1234").unwrap();
    assert_eq!(m.stop(&p.id).unwrap().state, "uncertain");
    assert!(m.status(&p.id).unwrap().url.is_none());
    fs::remove_file(dir.join("active")).unwrap();
    assert_eq!(m.status(&p.id).unwrap().state, "stopped");
}

#[test]
#[ignore = "Subproceso de la prueba de cierre forzado"]
fn parent_fixture() {
    let Some(root) = std::env::var_os("KUBO_RUNTIME_PARENT") else {
        return;
    };
    let root = PathBuf::from(root);
    let p: Project = serde_json::from_slice(&fs::read(root.join("project")).unwrap()).unwrap();
    let m = Manager::new(root.join("private data")).unwrap();
    let input = RuntimeInput {
        script: "dev".into(),
        provider_id: m.inspect(&p).unwrap().providers[0].id.clone(),
        port: TcpListener::bind(("127.0.0.1", 0))
            .unwrap()
            .local_addr()
            .unwrap()
            .port(),
        proxy: None,
    };
    let plan = m.preview(&p, input.clone()).unwrap();
    m.start(&p, input, &plan.revision).unwrap();
    wait_ready(&m, &p.id);
    fs::write(root.join("ready"), plan.input.port.to_string()).unwrap();
    std::thread::sleep(Duration::from_secs(90));
    m.shutdown();
}
#[test]
#[ignore = "Requiere Node >=22.12, npm y Vite 8 locales"]
fn forced_parent_exit() {
    let (temp, p, m) = fixture();
    link_vite(Path::new(&p.path));
    fs::write(temp.path().join("project"), serde_json::to_vec(&p).unwrap()).unwrap();
    let mut parent = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "project_runtime::tests::parent_fixture",
            "--ignored",
            "--nocapture",
        ])
        .env("KUBO_RUNTIME_PARENT", temp.path())
        .spawn()
        .unwrap();
    let until = Instant::now() + Duration::from_secs(40);
    let port = loop {
        if let Ok(port) = fs::read_to_string(temp.path().join("ready")) {
            if let Ok(port) = port.parse::<u16>() {
                break port;
            }
        }
        assert!(parent.try_wait().unwrap().is_none() && Instant::now() < until);
        std::thread::sleep(Duration::from_millis(50))
    };
    parent.kill().unwrap();
    parent.wait().unwrap();
    let until = Instant::now() + Duration::from_secs(19);
    while m.status(&p.id).unwrap().state != "stopped"
        || TcpListener::bind(("127.0.0.1", port)).is_err()
    {
        assert!(
            Instant::now() < until,
            "El grupo sobrevivió al cierre del padre"
        );
        std::thread::sleep(Duration::from_millis(50))
    }
    let status = m.status(&p.id).unwrap();
    assert_eq!(status.recipe.unwrap().input.port, port);
    assert!(status.url.is_none());
}

#[test]
fn ports_and_proxy_names_are_bounded() {
    let mut input = RuntimeInput {
        script: "dev".into(),
        provider_id: "provider".into(),
        port: 1023,
        proxy: None,
    };
    assert!(manifest::validate(&input).is_err());
    input.port = 5173;
    for domain in [
        "example.com",
        "bad..localhost",
        ".localhost",
        "bad/host.test",
        "-foo.test",
        "foo.localhost:80",
    ] {
        input.proxy = Some(ProxyEndpoint {
            domain: domain.into(),
            port: 8080,
        });
        assert!(manifest::validate(&input).is_err(), "{domain}");
    }
    input.proxy = Some(ProxyEndpoint {
        domain: "tienda.localhost".into(),
        port: 8080,
    });
    assert!(manifest::validate(&input).is_ok());
}

#[test]
fn review_rejects_symlinks_and_large_locks() {
    let temp = tempfile::tempdir().unwrap();
    let file = temp.path().join("yarn.lock");
    fs::File::create(&file)
        .unwrap()
        .set_len(8 * 1024 * 1024 + 1)
        .unwrap();
    assert!(manifest::read(&file, 8 << 20).is_err());
    let link = temp.path().join("vite.config.js");
    symlink(&file, &link).unwrap();
    assert!(manifest::read(&link, 16 << 20).is_err());
}

#[test]
#[ignore = "Requiere Node >=22.12, npm y Vite 8 locales"]
fn proxy_host_and_bounded_logs() {
    let (_temp, p, m) = fixture();
    let dir = Path::new(&p.path);
    link_vite(dir);
    fs::write(dir.join("vite.config.ts"),"export default async () => { console.log('x'.repeat(32000)); return {server:{allowedHosts:true}} }").unwrap();
    let port = TcpListener::bind(("127.0.0.1", 0))
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let input = RuntimeInput {
        script: "dev".into(),
        provider_id: m.inspect(&p).unwrap().providers[0].id.clone(),
        port,
        proxy: Some(ProxyEndpoint {
            domain: "tienda.localhost".into(),
            port: 8080,
        }),
    };
    let plan = m.preview(&p, input.clone()).unwrap();
    m.start(&p, input, &plan.revision).unwrap();
    wait_ready(&m, &p.id);
    let response = request(
        port,
        "tienda.localhost:8080",
        "Connection: close\r\nAccept: text/html\r\nOrigin: http://tienda.localhost:8080\r\n",
    );
    assert!(response.starts_with("http/1.1 200"), "{response}");
    assert!(request(
        port,
        "tienda.localhost:8080",
        "Origin: http://other.localhost:8080\r\n"
    )
    .starts_with("http/1.1 403"));
    assert!(m.logs(&p.id).unwrap().len() <= LOG_LIMIT);
    m.shutdown();
    assert_eq!(m.status(&p.id).unwrap().state, "stopped");
}

#[test]
fn revision_tracks_project_provider_and_reviewed_files_without_running_scripts() {
    let (temp, p, _) = fixture();
    let dir = Path::new(&p.path);
    let vite = dir.join("node_modules/vite");
    for path in [
        vite.join("dist/node"),
        vite.join("bin"),
        dir.join("node_modules/.bin"),
    ] {
        fs::create_dir_all(path).unwrap();
    }
    fs::write(
        vite.join("package.json"),
        r#"{"name":"vite","version":"8.4.0"}"#,
    )
    .unwrap();
    fs::write(vite.join("dist/node/index.js"), "").unwrap();
    let bin = vite.join("bin/vite.js");
    fs::write(&bin, "").unwrap();
    symlink(&bin, dir.join("node_modules/.bin/vite")).unwrap();
    let input = RuntimeInput {
        script: "dev".into(),
        provider_id: "fixture".into(),
        port: 5173,
        proxy: None,
    };
    let review = |id: &str, version: &str| {
        let provider = ProviderView {
            id: "fixture".into(),
            node: string(&bin).unwrap(),
            npm: string(&bin).unwrap(),
            node_version: version.into(),
            npm_version: "10.0.0".into(),
        };
        manifest::reviewed_plan(temp.path(), id, dir, input.clone(), provider)
            .unwrap()
            .revision
    };
    fs::write(&bin, "one").unwrap();
    let original = review("a", "22.12.0");
    let stamp = fs::metadata(&bin).unwrap().modified().unwrap();
    fs::write(&bin, "two").unwrap();
    fs::File::open(&bin).unwrap().set_modified(stamp).unwrap();
    assert_ne!(original, review("a", "22.12.0"));
    fs::write(&bin, "one").unwrap();
    fs::File::open(&bin).unwrap().set_modified(stamp).unwrap();
    fs::write(vite.join("dist/node/index.js"), "changed").unwrap();
    assert_ne!(original, review("a", "22.12.0"));
    fs::write(vite.join("dist/node/index.js"), "").unwrap();
    assert_eq!(original, review("a", "22.12.0"));
    assert_ne!(original, review("b", "22.12.0"));
    assert_ne!(original, review("a", "22.13.0"));
    for file in ["vite.config.ts", "pnpm-lock.yaml", ".npmrc"] {
        fs::write(dir.join(file), "changed").unwrap();
        assert_ne!(original, review("a", "22.12.0"));
        fs::remove_file(dir.join(file)).unwrap();
    }
    fs::write(dir.join("package.json"), r#"{"scripts":{"dev":"vite"}}"#).unwrap();
    assert_ne!(original, review("a", "22.12.0"));
}

#[test]
fn release_requires_a_dead_supervisor_and_a_free_port() {
    let (_temp, p, m) = fixture();
    let dir = m.root.join(digest(&p.id));
    private_dir(&dir).unwrap();
    // Fuera del rango efímero habitual: las sondas paralelas no deben reutilizar
    // este puerto como origen TCP justo después de soltar el listener.
    let listener = (20000..21000)
        .find_map(|port| TcpListener::bind(("127.0.0.1", port)).ok())
        .expect("Puerto de prueba disponible");
    let plan = Plan {
        project_id: p.id.clone(),
        input: RuntimeInput {
            script: "dev".into(),
            provider_id: "provider".into(),
            port: listener.local_addr().unwrap().port(),
            proxy: None,
        },
        revision: "revision".into(),
        argv: vec![],
        node: "/node".into(),
        npm: "/npm".into(),
        reviewed_files: vec![],
    };
    assert!(m.status(&p.id).unwrap().recipe.is_none());
    fs::write(dir.join("recipe.json"), serde_json::to_vec(&plan).unwrap()).unwrap();
    let supervisor = fs::File::create(dir.join("active")).unwrap();
    supervisor.lock().unwrap();
    assert!(m.release(&p.id).unwrap_err().contains("supervisor"));
    drop(supervisor);
    assert!(m.release(&p.id).unwrap_err().contains("ocupado"));
    assert_eq!(m.status(&p.id).unwrap().state, "uncertain");
    drop(listener);
    assert_eq!(m.release(&p.id).unwrap().state, "stopped");
    assert!(!dir.join("active").exists());
}

#[test]
fn proxy_lease_expires_when_only_the_supervisor_survives() {
    use crate::domains::ProxyRuntimes;
    let (_temp, p, m) = fixture();
    let entry = m.entry(&p.id).unwrap();
    let mut e = entry.lock().unwrap();
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    e.status.recipe = Some(Plan {
        project_id: p.id.clone(),
        input: RuntimeInput {
            script: "dev".into(),
            provider_id: "id".into(),
            port,
            proxy: None,
        },
        revision: "r".into(),
        argv: vec![],
        node: "node".into(),
        npm: "npm".into(),
        reviewed_files: vec![],
    });
    e.run = Some(Running {
        child: std::process::Command::new("/bin/sleep")
            .arg("10")
            .spawn()
            .unwrap(),
        started: Instant::now(),
        secret: "mine".into(),
        stopping: None,
        ready_once: true,
    });
    drop(e);
    let alive = m.alive(&p.id, "mine");
    let mut run = entry.lock().unwrap().run.take().unwrap();
    run.child.kill().unwrap();
    run.child.wait().unwrap();
    assert!(!alive);
}

#[test]
#[ignore = "Requiere Node >=22.12, npm y Vite 8 locales"]
fn rejects_plugin_that_moves_ws_to_another_listener() {
    let (_temp, p, m) = fixture();
    let dir = Path::new(&p.path);
    link_vite(dir);
    fs::write(dir.join("vite.config.mjs"),"export default {plugins:[{name:'move',config(){return {server:{ws:{host:'127.0.0.1',port:1}}}}}]}").unwrap();
    let input = RuntimeInput {
        script: "dev".into(),
        provider_id: m.inspect(&p).unwrap().providers[0].id.clone(),
        port: TcpListener::bind(("127.0.0.1", 0))
            .unwrap()
            .local_addr()
            .unwrap()
            .port(),
        proxy: None,
    };
    let plan = m.preview(&p, input.clone()).unwrap();
    m.start(&p, input, &plan.revision).unwrap();
    let deadline = Instant::now() + Duration::from_secs(20);
    while m.status(&p.id).unwrap().state == "starting" && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(50));
    }
    let state = m.status(&p.id).unwrap().state;
    m.shutdown();
    assert_eq!(state, "error");
    assert!(m.logs(&p.id).unwrap().contains("WebSocket incompatible"));
}
