use crate::{discovery, probe};
use serde::Serialize;
use std::collections::HashSet;
use std::env;
use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[cfg(test)]
mod tests;

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum BinaryStatus {
    Detected,
    NotFound,
    Unknown,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum PortStatus {
    Open,
    Closed,
    Unknown,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceReport {
    id: &'static str,
    name: &'static str,
    kind: &'static str,
    binary_status: BinaryStatus,
    executable: Option<String>,
    version: Option<String>,
    process_status: &'static str,
    ownership: &'static str,
    port: Option<u16>,
    port_status: Option<PortStatus>,
    diagnostic: Option<&'static str>,
    source: Option<&'static str>,
    installations: Vec<Installation>,
    health_status: &'static str,
    health_detail: Option<&'static str>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Installation {
    executable: String,
    source: &'static str,
    version: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EnvironmentReport {
    platform: &'static str,
    architecture: &'static str,
    inspected_at: u64,
    services: Vec<ServiceReport>,
}

struct ServiceDefinition {
    id: &'static str,
    name: &'static str,
    kind: &'static str,
    binaries: &'static [&'static str],
    port: Option<u16>,
}

const SERVICES: &[ServiceDefinition] = &[
    ServiceDefinition {
        id: "apache",
        name: "Apache",
        kind: "server",
        binaries: &["httpd", "apache2"],
        port: Some(80),
    },
    ServiceDefinition {
        id: "php",
        name: "PHP",
        kind: "runtime",
        binaries: &["php"],
        port: None,
    },
    ServiceDefinition {
        id: "mysql",
        name: "MySQL",
        kind: "database",
        binaries: &["mysqld"],
        port: Some(3306),
    },
    ServiceDefinition {
        id: "postgresql",
        name: "PostgreSQL",
        kind: "database",
        binaries: &["postgres"],
        port: Some(5432),
    },
    ServiceDefinition {
        id: "mongodb",
        name: "MongoDB",
        kind: "database",
        binaries: &["mongod"],
        port: Some(27017),
    },
    ServiceDefinition {
        id: "node",
        name: "Node.js",
        kind: "runtime",
        binaries: &["node", "nodejs"],
        port: None,
    },
    ServiceDefinition {
        id: "python",
        name: "Python",
        kind: "runtime",
        binaries: &["python3"],
        port: None,
    },
];

fn search_directories() -> Vec<discovery::SearchDirectory> {
    let home = env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from);
    #[cfg(windows)]
    let root = PathBuf::from(format!(
        "{}\\",
        env::var("SystemDrive").unwrap_or_else(|_| "C:".into())
    ));
    #[cfg(not(windows))]
    let root = PathBuf::from("/");
    discovery::directories(
        env::consts::OS,
        home.as_deref(),
        &root,
        env::var_os("PATH").as_deref(),
    )
}

fn executable(path: &Path) -> io::Result<bool> {
    let metadata = std::fs::metadata(path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        Ok(metadata.is_file() && metadata.permissions().mode() & 0o111 != 0)
    }
    #[cfg(not(unix))]
    {
        Ok(metadata.is_file())
    }
}

fn find_binary(names: &[&str], directories: &[PathBuf]) -> (BinaryStatus, Option<String>) {
    find_binary_for(names, directories, env::consts::OS)
}

fn find_binary_for(
    names: &[&str],
    directories: &[PathBuf],
    platform: &str,
) -> (BinaryStatus, Option<String>) {
    let mut inaccessible = false;
    for directory in directories.iter().filter(|path| path.is_absolute()) {
        for name in names {
            let path = directory.join(if platform == "windows" {
                format!("{name}.exe")
            } else {
                (*name).into()
            });
            match executable(&path) {
                Ok(true) => {
                    return (
                        BinaryStatus::Detected,
                        Some(path.to_string_lossy().into_owned()),
                    )
                }
                Err(error) if error.kind() != io::ErrorKind::NotFound => inaccessible = true,
                _ => {}
            }
        }
    }
    (
        if inaccessible {
            BinaryStatus::Unknown
        } else {
            BinaryStatus::NotFound
        },
        None,
    )
}

fn probe_address(address: SocketAddr) -> PortStatus {
    match TcpStream::connect_timeout(&address, Duration::from_millis(180)) {
        Ok(_) => PortStatus::Open,
        Err(error) if error.kind() == io::ErrorKind::ConnectionRefused => PortStatus::Closed,
        Err(_) => PortStatus::Unknown,
    }
}

fn combine_ports(ipv4: PortStatus, ipv6: PortStatus) -> PortStatus {
    if ipv4 == PortStatus::Open || ipv6 == PortStatus::Open {
        PortStatus::Open
    } else if ipv4 == PortStatus::Closed && ipv6 == PortStatus::Closed {
        PortStatus::Closed
    } else {
        PortStatus::Unknown
    }
}

fn probe_port(port: u16) -> PortStatus {
    combine_ports(
        probe_address(SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), port)),
        probe_address(SocketAddr::new(IpAddr::V6(Ipv6Addr::LOCALHOST), port)),
    )
}

fn installations(
    names: &[&str],
    directories: &[discovery::SearchDirectory],
) -> (BinaryStatus, Vec<Installation>) {
    let mut found = Vec::new();
    let mut seen = HashSet::new();
    let mut inaccessible = false;
    for directory in directories {
        let (status, path) = find_binary(names, std::slice::from_ref(&directory.path));
        inaccessible |= status == BinaryStatus::Unknown;
        if let Some(path) = path {
            if let Ok(canonical) = std::fs::canonicalize(&path) {
                if seen.insert(canonical) {
                    found.push(Installation {
                        executable: path,
                        source: directory.source,
                        version: None,
                    });
                    if found.len() == 16 {
                        break;
                    }
                }
            }
        }
    }
    let status = if !found.is_empty() {
        BinaryStatus::Detected
    } else if inaccessible {
        BinaryStatus::Unknown
    } else {
        BinaryStatus::NotFound
    };
    (status, found)
}

fn version_args(service: &str) -> &'static [&'static str] {
    match service {
        "apache" => &["-v"],
        "php" => &["-n", "--version"],
        "mysql" => &["--no-defaults", "--version"],
        "python" => &["-I", "-S", "--version"],
        _ => &["--version"],
    }
}

fn version_timeout(source: &str, platform: &str) -> Duration {
    if source == "XAMPP" && platform == "macos" {
        Duration::from_secs(12)
    } else {
        Duration::from_millis(1500)
    }
}

fn postgres_health(
    directories: &[discovery::SearchDirectory],
) -> (&'static str, Option<&'static str>) {
    let (_, tools) = installations(&["pg_isready"], directories);
    if let Some(tool) = tools.first() {
        if let Ok(output) = probe::run(
            Path::new(&tool.executable),
            &["-h", "127.0.0.1", "-p", "5432", "-t", "3"],
            Duration::from_secs(5),
        ) {
            return match output.code {
                Some(0) => ("accepting", Some("pg_isready confirma que PostgreSQL acepta conexiones en 127.0.0.1:5432. No identifica la instalación propietaria ni consulta tus datos.")),
                Some(1) => ("rejecting", Some("PostgreSQL respondió pero está rechazando conexiones en el puerto predeterminado.")),
                Some(2) => ("not_responding", Some("No responde PostgreSQL en 127.0.0.1:5432; podría usar otro puerto.")),
                _ => ("unknown", Some("No se pudo verificar PostgreSQL con pg_isready.")),
            };
        }
    }
    ("unknown", None)
}

fn inspect_service(
    definition: &ServiceDefinition,
    directories: &[discovery::SearchDirectory],
) -> ServiceReport {
    let (binary_status, mut found) = installations(definition.binaries, directories);
    let mut diagnostic = match binary_status {
        BinaryStatus::NotFound => {
            Some("No encontrado en las rutas revisadas; puede existir en otra ubicación.")
        }
        BinaryStatus::Unknown => {
            Some("No se pudieron revisar todas las rutas. Comprueba sus permisos.")
        }
        BinaryStatus::Detected => None,
    };
    if let Some(primary) = found.first_mut() {
        match probe::run(Path::new(&primary.executable), version_args(definition.id), version_timeout(primary.source, env::consts::OS)) {
                Ok(output) if output.code == Some(0) => {
                    primary.version = probe::version(definition.id, &output.stdout).or_else(|| probe::version(definition.id, &output.stderr));
                    if primary.version.is_none() { diagnostic = Some("Ejecutable detectado; su respuesta no permitió verificar la versión."); }
                }
                Err(reason) => diagnostic = Some(reason),
                _ => diagnostic = Some("La sonda de versión terminó sin éxito. Comprueba arquitectura y dependencias de esa instalación."),
            }
    }
    let version = found.first().and_then(|item| item.version.clone());
    let (health_status, health_detail) = if definition.id == "postgresql" {
        postgres_health(directories)
    } else {
        ("unknown", None)
    };
    ServiceReport {
        id: definition.id,
        name: if definition.id == "mysql"
            && version
                .as_deref()
                .is_some_and(|version| version.contains("MariaDB"))
        {
            "MySQL / MariaDB"
        } else {
            definition.name
        },
        kind: definition.kind,
        binary_status,
        executable: found.first().map(|item| item.executable.clone()),
        version,
        process_status: "unknown",
        ownership: "external",
        port: definition.port,
        port_status: definition.port.map(probe_port),
        diagnostic,
        source: found.first().map(|item| item.source),
        installations: found,
        health_status,
        health_detail,
    }
}

pub fn inspect() -> EnvironmentReport {
    let directories = search_directories();
    let directories = &directories;
    let services = std::thread::scope(|scope| {
        let jobs: Vec<_> = SERVICES
            .iter()
            .map(|definition| scope.spawn(move || inspect_service(definition, directories)))
            .collect();
        jobs.into_iter()
            .map(|job| {
                job.join()
                    .expect("La sonda de servicio terminó inesperadamente")
            })
            .collect()
    });
    EnvironmentReport {
        platform: env::consts::OS,
        architecture: env::consts::ARCH,
        inspected_at: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64,
        services,
    }
}
