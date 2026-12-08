use super::*;
use crate::project_runtime::{self as runtime, ProxyEndpoint, RuntimeInput};
use crate::projects::Project;
use std::os::unix::fs::symlink;

fn free_port() -> u16 {
    TcpListener::bind(("127.0.0.1", 0))
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}
fn compiled(temp: &tempfile::TempDir) -> PathBuf {
    let dist = temp.path().join("dist");
    fs::create_dir(&dist).unwrap();
    fs::write(dist.join("index.html"), "STATIC-INDEX").unwrap();
    fs::canonicalize(dist).unwrap()
}
fn apache() -> DomainProvider {
    providers().into_iter().next().expect("Apache requerido")
}

#[test]
fn old_registry_loads_as_php_and_keeps_its_format() {
    let (_temp, m) = manager();
    let old = r#"[{"domain":"viejo.localhost","projectPath":"/tmp/app","documentRoot":"/tmp/app","port":18090,"providerId":"xampp-macos"}]"#;
    fs::write(m.root.join("domains.json"), old).unwrap();
    let loaded = DomainManager::new(m.root.clone()).unwrap();
    let configs = loaded.inner.lock().unwrap().configs.clone();
    assert_eq!(configs[0].target, DomainTarget::Php);
    loaded.persist(&configs).unwrap();
    let saved = fs::read_to_string(m.root.join("domains.json")).unwrap();
    assert!(!saved.contains("target"), "{saved}");
}

#[test]
fn targets_are_tagged_and_reject_free_upstreams() {
    let parse = |v: &str| serde_json::from_str::<DomainTarget>(v);
    assert_eq!(
        parse(r#"{"kind":"static","spa":true}"#).unwrap(),
        DomainTarget::Static { spa: true }
    );
    assert_eq!(
        parse(r#"{"kind":"proxy","projectId":"a"}"#).unwrap(),
        DomainTarget::Proxy {
            project_id: "a".into()
        }
    );
    assert!(parse(r#"{"kind":"proxy","projectId":"a","url":"http://example.com"}"#).is_err());
    assert!(parse(r#"{"kind":"proxy","url":"http://example.com"}"#).is_err());
}

#[test]
fn static_root_must_be_a_compiled_folder() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().to_str().unwrap();
    assert!(static_root(path).is_err(), "sin index.html");
    fs::write(temp.path().join("index.html"), "").unwrap();
    assert!(static_root(path).is_ok());
    fs::write(temp.path().join("package.json"), "{}").unwrap();
    assert!(static_root(path).unwrap_err().contains("compilada"));
}

#[test]
#[ignore = "Apache propio sirviendo una carpeta estática temporal."]
fn real_static_domain_with_optional_spa_fallback() {
    let (temp, m) = manager();
    let dist = compiled(&temp);
    fs::write(temp.path().join("secret.txt"), "OUTSIDE").unwrap();
    symlink(temp.path().join("secret.txt"), dist.join("link.txt")).unwrap();
    for name in [".env", "page.php", "backup.sql"] {
        fs::write(dist.join(name), "PRIVATE").unwrap();
    }
    for spa in [false, true] {
        let port = free_port();
        let mut request = input(dist.to_str().unwrap().into(), apache().id, port);
        request.target = DomainTarget::Static { spa };
        let c = m.create(request).unwrap();
        let host = c.config.domain.clone();
        let started = m.start(&host).unwrap();
        assert_eq!(started.state, "ready", "{:?}", started.error);
        assert!(audit_request(port, &host, "/").contains("STATIC-INDEX"));
        let route = audit_request(port, &host, "/cuenta/perfil");
        assert_eq!(route.contains("STATIC-INDEX"), spa, "{route}");
        assert_eq!(route.starts_with("HTTP/1.1 404"), !spa, "{route}");
        for name in [".env", "page.php", "backup.sql", "link.txt"] {
            let response = audit_request(port, &host, &format!("/{name}"));
            assert!(response.starts_with("HTTP/1.1 403"), "{name}: {response}");
            assert!(!response.contains("PRIVATE") && !response.contains("OUTSIDE"));
        }
        assert!(audit_request(port, "otro.localhost", "/").starts_with("HTTP/1.1 421"));
        assert!(m
            .save_php_settings(&host, None)
            .unwrap_err()
            .contains("PHP"));
        m.stop(&host).unwrap();
        assert!(TcpListener::bind(("127.0.0.1", port)).is_ok());
        m.remove(&host).unwrap();
        assert!(!m.root.join(&host).exists());
        assert!(dist.join("index.html").is_file());
    }
}

fn vite_project(temp: &tempfile::TempDir) -> Project {
    let dir = temp.path().join("tienda");
    fs::create_dir_all(dir.join("node_modules/.bin")).unwrap();
    let vite = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../node_modules/vite")
        .canonicalize()
        .expect("npm ci antes de esta prueba");
    symlink(&vite, dir.join("node_modules/vite")).unwrap();
    symlink(vite.join("bin/vite.js"), dir.join("node_modules/.bin/vite")).unwrap();
    fs::write(dir.join("package.json"), r#"{"scripts":{"dev":"vite"}}"#).unwrap();
    fs::write(dir.join("index.html"), "<p>PROXY-INDEX</p>").unwrap();
    // SSE que nunca termina: solo llega si el proxy no acumula la respuesta.
    fs::write(
        dir.join("vite.config.mjs"),
        "export default {plugins:[{name:'sse',configureServer(s){s.middlewares.use('/sse',(q,r)=>{r.writeHead(200,{'Content-Type':'text/event-stream'});r.write('data: primero\\n\\n')})}}]}",
    )
    .unwrap();
    Project {
        id: "tienda".into(),
        path: dir.display().to_string(),
        name: "Tienda".into(),
        technology: String::new(),
        notes: String::new(),
        start_command: String::new(),
    }
}

fn start_runtime(runtimes: &runtime::Manager, p: &Project, domain: &str, external: u16) {
    let input = RuntimeInput {
        script: "dev".into(),
        provider_id: runtimes.inspect(p).unwrap().providers[0].id.clone(),
        port: free_port(),
        proxy: Some(ProxyEndpoint {
            domain: domain.into(),
            port: external,
        }),
    };
    let plan = runtimes.preview(p, input.clone()).unwrap();
    runtimes.start(p, input, &plan.revision).unwrap();
    let until = Instant::now() + Duration::from_secs(30);
    while runtimes.status(&p.id).unwrap().state != "ready" {
        assert!(Instant::now() < until, "{}", runtimes.logs(&p.id).unwrap());
        std::thread::sleep(Duration::from_millis(80));
    }
}

/// Lee hasta encontrar `needle` sin esperar a que la conexión termine.
fn read_until(stream: &mut TcpStream, seen: &mut Vec<u8>, needle: &str) {
    let until = Instant::now() + Duration::from_secs(10);
    while !String::from_utf8_lossy(seen).contains(needle) {
        assert!(
            Instant::now() < until,
            "falta {needle}: {}",
            String::from_utf8_lossy(seen)
        );
        let mut chunk = [0; 2048];
        match stream.read(&mut chunk) {
            Ok(0) => panic!("cerrado: {}", String::from_utf8_lossy(seen)),
            Ok(n) => seen.extend_from_slice(&chunk[..n]),
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
            Err(e) => panic!("{e}"),
        }
    }
}
fn open(port: u16, request: String) -> TcpStream {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_millis(200)))
        .unwrap();
    stream.write_all(request.as_bytes()).unwrap();
    stream
}

#[test]
#[ignore = "Apache y Vite 8 propios: HTTP, SSE, HMR y concesiones."]
fn real_proxy_to_an_owned_vite_project() {
    let (temp, m) = manager();
    let runtimes = Arc::new(runtime::Manager::new(temp.path().join("runtimes")).unwrap());
    m.set_runtimes(runtimes.clone());
    let p = vite_project(&temp);
    let port = free_port();
    let mut request = input(p.path.clone(), apache().id, port);
    request.target = DomainTarget::Proxy {
        project_id: p.id.clone(),
    };
    let c = m.create(request).unwrap();
    let host = c.config.domain.clone();

    let stopped = m.start(&host).unwrap();
    assert_eq!(stopped.state, "error", "sin proyecto en marcha");
    start_runtime(&runtimes, &p, "otro.localhost", port);
    assert_eq!(
        m.start(&host).unwrap().state,
        "error",
        "receta de otro dominio"
    );
    runtimes.stop(&p.id).unwrap();

    start_runtime(&runtimes, &p, &host, port);
    let started = m.start(&host).unwrap();
    assert_eq!(
        started.state,
        "ready",
        "{:?} {}",
        started.error,
        m.logs(&host).unwrap()
    );
    assert!(audit_request(port, &host, "/").contains("PROXY-INDEX"));
    assert!(audit_request(port, "ajeno.localhost", "/").starts_with("HTTP/1.1 421"));

    let mut sse = open(
        port,
        format!("GET /sse HTTP/1.1\r\nHost: {host}:{port}\r\n\r\n"),
    );
    read_until(&mut sse, &mut Vec::new(), "data: primero");

    // Como el navegador: el token del WebSocket viene dentro del cliente de Vite.
    let client = audit_request(port, &host, "/@vite/client");
    let token = client
        .split_once("wsToken = \"")
        .and_then(|(_, rest)| rest.split_once('"'))
        .map(|(token, _)| token)
        .expect("el cliente de Vite no expone wsToken");
    assert!(
        client.contains(&format!("\"{host}\"")),
        "el cliente HMR debe apuntar al dominio"
    );
    let mut socket = open(
        port,
        format!("GET /?token={token} HTTP/1.1\r\nHost: {host}:{port}\r\nOrigin: http://{host}:{port}\r\nConnection: Upgrade\r\nUpgrade: websocket\r\nSec-WebSocket-Version: 13\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Protocol: vite-hmr\r\n\r\n"),
    );
    let mut frames = Vec::new();
    read_until(&mut socket, &mut frames, "\"connected\"");
    assert!(String::from_utf8_lossy(&frames).starts_with("HTTP/1.1 101"));
    std::thread::sleep(Duration::from_millis(500));
    fs::write(Path::new(&p.path).join("index.html"), "<p>CAMBIO</p>").unwrap();
    read_until(&mut socket, &mut frames, "full-reload");
    drop((sse, socket));

    assert!(runtimes.stop(&p.id).unwrap_err().contains(&host));
    m.stop(&host).unwrap();
    assert_eq!(runtimes.stop(&p.id).unwrap().state, "stopped");

    // Si el proyecto muere, el proxy no puede quedar apuntando a su puerto.
    start_runtime(&runtimes, &p, &host, port);
    assert_eq!(m.start(&host).unwrap().state, "ready");
    runtimes.shutdown();
    m.reconcile_proxies();
    let after = m.list().unwrap().remove(0);
    assert_eq!(after.state, "error", "{:?}", after.error);
    assert!(TcpListener::bind(("127.0.0.1", port)).is_ok());
}

#[test]
fn static_index_must_not_be_a_symlink() {
    let temp = tempfile::tempdir().unwrap();
    let dist = compiled(&temp);
    let index = dist.join("index.html");
    let outside = temp.path().join("outside.html");
    fs::rename(&index, &outside).unwrap();
    symlink(outside, index).unwrap();
    assert!(static_root(dist.to_str().unwrap()).is_err());
}
