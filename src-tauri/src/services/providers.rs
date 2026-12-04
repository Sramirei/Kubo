use super::*;
use crate::{discovery, probe};
use std::time::Duration;
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Provider {
    pub id: String,
    pub label: String,
    pub kind: Kind,
    pub major: String,
    #[serde(skip)]
    pub bin: PathBuf,
}
pub fn providers() -> Vec<Provider> {
    let mut found = Vec::new();
    for dir in discovery::directories(std::env::consts::OS, None, Path::new("/"), None) {
        let Ok(postgres) = dir.path.join("postgres").canonicalize() else {
            continue;
        };
        let Some(bin) = postgres.parent() else {
            continue;
        };
        if found.iter().any(|p: &Provider| p.bin == bin) {
            continue;
        }
        let mut versions = Vec::new();
        for program in ["postgres", "initdb", "psql"] {
            if let Ok(out) = probe::run(&bin.join(program), &["--version"], Duration::from_secs(2))
            {
                if out.code == Some(0) {
                    if let Some(v) = probe::version("postgresql", &out.stdout) {
                        versions.push(v.split('.').next().unwrap_or("").to_owned());
                    }
                }
            }
        }
        if versions.len() != 3 || versions.iter().any(|v| v != &versions[0]) {
            continue;
        }
        let major = versions[0].clone();
        if !matches!(major.parse::<u32>(), Ok(14..=18)) {
            continue;
        }
        let hash = bin
            .to_string_lossy()
            .bytes()
            .fold(0xcbf29ce484222325u64, |h, b| {
                (h ^ b as u64).wrapping_mul(0x100000001b3)
            });
        found.push(Provider {
            id: format!("pg-{hash:016x}"),
            label: format!("PostgreSQL {major} · {}", dir.source),
            kind: Kind::Postgres,
            major,
            bin: bin.to_owned(),
        });
    }
    found.extend(
        crate::domains::providers()
            .into_iter()
            .filter(|p| p.available)
            .map(|p| Provider {
                id: p.id,
                label: p.label,
                kind: Kind::Apache,
                major: String::new(),
                bin: PathBuf::from(p.apache_path),
            }),
    );
    found
}
pub(super) fn resolve(id: &str) -> Result<Provider, String> {
    providers().into_iter().find(|p|p.id==id).ok_or_else(||"El proveedor ya no está disponible o no es compatible (PostgreSQL 14–18 / Apache con mod_php).".into())
}
pub(super) fn username() -> Result<String, String> {
    let out =
        probe::run(Path::new("/usr/bin/id"), &["-un"], Duration::from_secs(2)).map_err(error)?;
    let name = out.stdout.trim();
    if out.code != Some(0)
        || name.is_empty()
        || name.len() > 63
        || name.chars().any(char::is_control)
    {
        return Err("No se pudo identificar al usuario local.".into());
    }
    Ok(name.into())
}

pub(super) fn for_root(root: &Path) -> Vec<Provider> {
    let mut found = providers();
    let Some(parent) = root.parent() else {
        return found;
    };
    let components = parent.join("components");
    for (p, path) in crate::installer::store::installed_packages(&components) {
        match p.role {
            crate::installer::Role::Web => {}
            crate::installer::Role::Mysql | crate::installer::Role::Postgres => {
                let kind = if p.role == crate::installer::Role::Mysql {
                    Kind::Mysql
                } else {
                    Kind::Postgres
                };
                let major = if kind == Kind::Mysql {
                    p.version.split('.').take(2).collect::<Vec<_>>().join(".")
                } else {
                    p.version.split('.').next().unwrap_or("").into()
                };
                found.push(Provider {
                    id: format!("kubo-{}", p.id),
                    label: format!(
                        "{} {} · instalado por Kubo",
                        if kind == Kind::Mysql {
                            "MySQL"
                        } else {
                            "PostgreSQL"
                        },
                        p.version
                    ),
                    kind,
                    major,
                    bin: path.join("bin"),
                });
            }
        }
    }
    found.extend(
        crate::domains::providers_with_components(Some(&components))
            .into_iter()
            .filter(|p| p.available && p.id.starts_with("kubo-"))
            .map(|p| Provider {
                id: p.id,
                label: p.label,
                kind: Kind::Apache,
                major: String::new(),
                bin: PathBuf::from(p.apache_path),
            }),
    );
    found
}
pub(super) fn resolve_for(root: &Path, id: &str) -> Result<Provider, String> {
    if !id.starts_with("kubo-") {
        return resolve(id);
    }
    for_root(root)
        .into_iter()
        .find(|p| p.id == id)
        .ok_or_else(|| {
            "El proveedor instalado no está disponible o su registro no es válido.".into()
        })
}
