use super::environment::NativeEnvironment;
use super::operations::Environment;
use super::*;
use crate::{domains::DomainManager, project_runtime, projects};
use std::{
    fs,
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    path::Path,
    sync::Arc,
    time::{Duration, Instant},
};

pub(super) struct Fixture {
    pub root: tempfile::TempDir,
    pub env: NativeEnvironment,
    pub id: String,
}
pub(super) fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}
pub(super) fn fixture(files: &[(&str, &str)]) -> Fixture {
    let root = tempfile::tempdir().unwrap();
    let base = root.path().canonicalize().unwrap();
    let project = base.join("project");
    for (name, content) in files {
        let path = project.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }
    let registry = base.join("projects.json");
    let id = projects::save(
        &registry,
        projects::Project {
            id: String::new(),
            name: "Prueba".into(),
            path: project.to_str().unwrap().into(),
            technology: String::new(),
            start_command: String::new(),
            notes: String::new(),
        },
    )
    .unwrap()[0]
        .project
        .id
        .clone();
    let runtimes = Arc::new(project_runtime::Manager::new(base.join("runtimes")).unwrap());
    let domains = Arc::new(DomainManager::new(base.join("domains")).unwrap());
    domains.set_runtimes(runtimes.clone());
    Fixture {
        env: NativeEnvironment {
            registry,
            runtimes,
            gate: Default::default(),
            domains,
        },
        id,
        root,
    }
}
fn request(body: serde_json::Value) -> EnvironmentRequest {
    let mut request: EnvironmentRequest = serde_json::from_value(body).unwrap();
    request.validate().unwrap();
    request
}

#[test]
fn identity_follows_the_registered_folder() {
    let f = fixture(&[("index.html", "hola")]);
    let first = f.env.identity(&f.id).unwrap();
    assert!(f.env.identity("otro").is_err());
    fs::rename(f.root.path().join("project"), f.root.path().join("moved")).unwrap();
    assert!(f.env.identity(&f.id).is_err());
    fs::create_dir(f.root.path().join("project")).unwrap();
    assert_eq!(f.env.identity(&f.id).unwrap(), first);
}

#[test]
fn static_plans_never_publish_a_folder_outside_the_project() {
    let f = fixture(&[("package.json", "{}")]);
    let outside = f.root.path().join("private");
    fs::create_dir(&outside).unwrap();
    fs::write(outside.join("index.html"), "secreto").unwrap();
    std::os::unix::fs::symlink(&outside, f.root.path().join("project/dist")).unwrap();
    for folder in [None, Some("dist")] {
        let mut body = serde_json::json!({"resourceId":"r","domain":{"name":"a.localhost","port":8088,"type":"static"}});
        if let Some(folder) = folder {
            body["domain"]["folder"] = folder.into();
        }
        let error = f.env.prepare(&f.id, &request(body)).unwrap_err();
        assert!(!error.contains(f.root.path().to_str().unwrap()), "{error}");
    }
}

pub(super) fn get(port: u16, host: &str) -> String {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    write!(
        stream,
        "GET / HTTP/1.1\r\nHost: {host}:{port}\r\nConnection: close\r\n\r\n"
    )
    .unwrap();
    let mut response = String::new();
    let _ = stream.read_to_string(&mut response);
    response
}
pub(super) fn link_vite(project: &Path) {
    let vite = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("node_modules/vite")
        .canonicalize()
        .expect("Instala las dependencias de Kubo antes de esta prueba");
    fs::create_dir_all(project.join("node_modules/.bin")).unwrap();
    std::os::unix::fs::symlink(&vite, project.join("node_modules/vite")).unwrap();
    std::os::unix::fs::symlink(
        vite.join("bin/vite.js"),
        project.join("node_modules/.bin/vite"),
    )
    .unwrap();
}

/// Recorrido completo con Node, Vite y Apache reales, aprobado desde `Operations`.
#[tokio::test]
#[ignore = "Requiere Apache, Node >=22.12 y Vite 8 locales"]
async fn real_approved_plan_publishes_and_stops_a_vite_project() {
    let f = fixture(&[
        (
            "package.json",
            r#"{"scripts":{"dev":"vite"},"devDependencies":{"vite":"^8.0.0"}}"#,
        ),
        ("package-lock.json", "{}"),
        ("index.html", "<h1>kubo-mcp-real</h1>"),
    ]);
    link_vite(&f.root.path().join("project"));
    let Fixture {
        env,
        id,
        root: _root,
    } = f;
    let (runtime_port, domain_port) = (free_port(), free_port());
    let env = Arc::new(env);
    let prepared = env
        .prepare(
            &id,
            &request(serde_json::json!({
                "resourceId":"r",
                "runtime":{"script":"dev","port":runtime_port},
                "domain":{"name":"mcp.localhost","port":domain_port,"type":"proxy"}
            })),
        )
        .unwrap();
    let operations = Arc::new(operations::Operations::default());
    let actor = operations::Actor {
        id: "c".into(),
        name: "QA".into(),
        revoked: Default::default(),
    };
    let resource = Resource {
        view: ResourceView {
            id: "r".into(),
            label: "Proyecto".into(),
            kind: "project".into(),
            operate: true,
        },
        selection: Selection::Project {
            project_id: id.clone(),
            operate: true,
        },
        identity: env.identity(&id).unwrap(),
    };
    let plan = operations.propose(&actor, &resource, prepared).unwrap();
    let plan_id = plan["planId"].as_str().unwrap();
    operations.approve(plan_id, false).unwrap();
    let finish = |operation: serde_json::Value| {
        let operations = operations.clone();
        let operation_id = operation["operationId"].as_str().unwrap().to_owned();
        let until = Instant::now() + Duration::from_secs(90);
        loop {
            let status = operations.status("c", &operation_id).unwrap();
            if status["status"] != "running" {
                return status;
            }
            assert!(Instant::now() < until, "{status}");
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    let done = finish(operations.apply("c", plan_id, env.clone()).unwrap());
    assert_eq!(
        done["status"],
        "complete",
        "{done} {:?}",
        operations.views()[0].detail
    );
    assert!(get(domain_port, "mcp.localhost").contains("kubo-mcp-real"));
    // La revisión guardada en el proceso sigue siendo la misma. La del disco cambió.
    let reuse = env
        .prepare(
            &id,
            &request(serde_json::json!({
                "resourceId":"r","runtime":{"script":"dev","port":runtime_port},
                "domain":{"name":"mcp.localhost","port":domain_port,"type":"proxy"}
            })),
        )
        .unwrap();
    assert!(!reuse.runtime.as_ref().unwrap().starts);
    let plan = operations.propose(&actor, &resource, reuse).unwrap();
    let reuse_id = plan["planId"].as_str().unwrap();
    operations.approve(reuse_id, false).unwrap();
    fs::write(_root.path().join("project/package-lock.json"), "{ }").unwrap();
    let stale = finish(operations.apply("c", reuse_id, env.clone()).unwrap());
    assert_eq!(stale["status"], "error", "{stale}");
    assert_eq!(stale["steps"], serde_json::json!([]));
    assert!(get(domain_port, "mcp.localhost").contains("kubo-mcp-real"));
    let stop = operations
        .propose_stop(&actor, &resource, env.as_ref())
        .unwrap();
    let stop_id = stop["planId"].as_str().unwrap();
    operations.approve(stop_id, false).unwrap();
    let stopped = finish(operations.apply("c", stop_id, env.clone()).unwrap());
    assert_eq!(stopped["status"], "complete", "{stopped}");
    assert!(TcpListener::bind(("127.0.0.1", runtime_port)).is_ok());
    assert!(TcpListener::bind(("127.0.0.1", domain_port)).is_ok());
}

#[test]
fn approved_static_folder_cannot_be_redirected_before_creation() {
    let f = fixture(&[("dist/index.html", "hola")]);
    if f.env.domains.provider_list().is_empty() {
        return;
    }
    let request = request(
        serde_json::json!({"resourceId":"r","domain":{"name":"a.localhost","port":8088,"type":"static","folder":"dist"}}),
    );
    let step = f.env.prepare(&f.id, &request).unwrap().domain.unwrap();
    let dist = f.root.path().join("project/dist");
    let outside = f.root.path().join("private");
    fs::rename(&dist, &outside).unwrap();
    std::os::unix::fs::symlink(&outside, &dist).unwrap();
    assert!(f.env.create_domain(&step, &|| Ok(())).is_err());
    assert!(f.env.domains.list().unwrap().is_empty());
}

#[test]
fn recreated_domain_rejects_stale_start_and_removal_even_with_identical_config() {
    let f = fixture(&[("dist/index.html", "hola")]);
    if f.env.domains.provider_list().is_empty() {
        return;
    }
    let request = request(
        serde_json::json!({"resourceId":"r","domain":{"name":"a.localhost","port":8088,"type":"static","folder":"dist"}}),
    );
    let step = f.env.prepare(&f.id, &request).unwrap().domain.unwrap();
    let name = &step.input.domain;
    let old = f.env.create_domain(&step, &|| Ok(())).unwrap();
    f.env.domains.remove(name).unwrap();
    let new = f.env.create_domain(&step, &|| Ok(())).unwrap();
    assert_ne!(old, new);
    assert!(f.env.start_domain(name, old, &|| Ok(())).is_err());
    assert!(f.env.remove_domain(name, old, &|| Ok(())).is_err());
    assert_eq!(f.env.domain(name).unwrap().unwrap().generation, new);
}
