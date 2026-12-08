use super::*;
use std::collections::{BTreeMap, HashSet};
const MIB: u64 = 1 << 20;
const CONFIG: [&str; 6] = [
    "vite.config.js",
    "vite.config.mjs",
    "vite.config.ts",
    "vite.config.cjs",
    "vite.config.mts",
    "vite.config.cts",
];
const LOCK: [&str; 6] = [
    "package-lock.json",
    "npm-shrinkwrap.json",
    "yarn.lock",
    "pnpm-lock.yaml",
    "bun.lock",
    "bun.lockb",
];

pub(super) fn read(path: &Path, limit: u64) -> Result<Option<Vec<u8>>, String> {
    let meta = match fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(err(e)),
    };
    if !meta.is_file() || meta.len() > limit {
        return Err(format!(
            "Archivo no regular o demasiado grande: {}",
            path.display()
        ));
    }
    let mut options = fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        // A replacement symlink or FIFO must not escape or stall a review.
        options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    let file = options.open(path).map_err(err)?;
    if !file.metadata().map_err(err)?.is_file() {
        return Err("Se esperaba un archivo regular.".into());
    }
    let mut bytes = Vec::new();
    file.take(limit + 1).read_to_end(&mut bytes).map_err(err)?;
    if bytes.len() as u64 > limit {
        return Err("Archivo demasiado grande.".into());
    }
    Ok(Some(bytes))
}
pub(super) fn folder(p: &Project) -> Result<PathBuf, String> {
    let path = Path::new(&p.path);
    if !path.is_absolute() || !path.is_dir() {
        return Err("Carpeta del proyecto no disponible.".into());
    }
    path.canonicalize().map_err(err)
}
fn package(dir: &Path) -> Result<Vec<u8>, String> {
    read(&dir.join("package.json"), MIB)?
        .ok_or_else(|| "No se encontró package.json en el proyecto.".into())
}
#[derive(Deserialize)]
struct Package {
    #[serde(default)]
    scripts: BTreeMap<String, String>,
}
fn parse(bytes: &[u8]) -> Result<Vec<ScriptView>, String> {
    let Package { scripts } =
        serde_json::from_slice(bytes).map_err(|_| "package.json o sus scripts no son válidos.")?;
    if scripts.len() > 128 {
        return Err("Se admiten hasta 128 scripts.".into());
    }
    Ok(scripts
        .iter()
        .map(|(name, command)| {
            let reason = if name.is_empty()
                || name.len() > 80
                || name.starts_with('-')
                || !name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_:.-".contains(&b))
            {
                Some("Nombre de script incompatible.")
            } else if command != "vite" {
                Some("Solo se admite el comando directo vite sin opciones.")
            } else if ["pre", "post"]
                .iter()
                .any(|prefix| scripts.contains_key(&format!("{prefix}{name}")))
            {
                Some("No se admiten hooks pre ni post.")
            } else {
                None
            };
            ScriptView {
                name: name.clone(),
                command: command.clone(),
                supported: reason.is_none(),
                reason: reason.map(str::to_owned),
            }
        })
        .collect())
}
pub(super) fn scripts(dir: &Path) -> Result<Vec<ScriptView>, String> {
    parse(&package(dir)?)
}
fn version(node: &Path, args: &[&str]) -> Option<String> {
    let output = crate::probe::run(node, args, Duration::from_secs(3)).ok()?;
    let v = output.stdout.trim().trim_start_matches('v');
    (output.code == Some(0)
        && v.len() <= 64
        && v.split('.').count() == 3
        && v.split('.').all(|n| n.parse::<u32>().is_ok()))
    .then(|| v.into())
}
fn versions(node: &str, npm: &str) -> Option<(String, String)> {
    let node_version = version(Path::new(node), &["--version"])?;
    let mut n = node_version.split('.').map(|s| s.parse::<u32>().ok());
    if (n.next()??, n.next()??) < (22, 12) {
        return None;
    }
    Some((node_version, version(Path::new(node), &[npm, "--version"])?))
}

// La selección lleva las versiones observadas durante la inspección. Reconstruir
// el plan es pasivo. Solo tras comparar la revisión se vuelven a ejecutar sondas.
#[cfg(unix)]
pub(super) fn verify_versions(plan: &Plan) -> Result<(), String> {
    let (node, npm) = versions(&plan.node, &plan.npm).ok_or("Proveedor Node/npm no disponible.")?;
    let path_id = digest(format!("{}\0{}", plan.node, plan.npm));
    if plan.input.provider_id != format!("{path_id}@{node}@{npm}") {
        return Err("Las versiones del proveedor cambiaron. Revisa la receta.".into());
    }
    Ok(())
}

fn providers(project: &Path, selected: Option<&str>) -> Vec<ProviderView> {
    let selected = match selected {
        Some(value) => {
            let Some((id, pair)) = value.split_once('@') else {
                return vec![];
            };
            let Some((node, npm)) = pair.split_once('@') else {
                return vec![];
            };
            Some((id, node, npm))
        }
        None => None,
    };
    let mut seen = HashSet::new();
    crate::discovery::environment_directories()
        .into_iter()
        .filter_map(|d| {
            let node = d.path.join("node").canonicalize().ok()?;
            let npm = d.path.join("npm").canonicalize().ok()?;
            if node.starts_with(project)
                || npm.starts_with(project)
                || node.file_name()? != "node"
                || npm.file_name()? != "npm-cli.js"
                || !node.is_file()
                || !npm.is_file()
            {
                return None;
            }
            let node = string(&node).ok()?;
            let npm = string(&npm).ok()?;
            let id = digest(format!("{node}\0{npm}"));
            if !seen.insert(id.clone()) || selected.is_some_and(|s| s.0 != id) {
                return None;
            }
            Some((id, node, npm))
        })
        .take(16)
        .filter_map(|(id, node, npm)| {
            let (node_version, npm_version) = match selected {
                Some((_, n, m)) => (n.to_owned(), m.to_owned()),
                None => versions(&node, &npm)?,
            };
            Some(ProviderView {
                id: format!("{id}@{node_version}@{npm_version}"),
                node,
                npm,
                node_version,
                npm_version,
            })
        })
        .collect()
}
fn vite(dir: &Path) -> Result<(PathBuf, Vec<u8>), String> {
    let missing = "Instala Vite 8 y su ejecutable local en node_modules del proyecto.";
    let vite = dir
        .join("node_modules/vite")
        .canonicalize()
        .map_err(|_| missing)?;
    let bytes = read(&vite.join("package.json"), MIB)?.ok_or(missing)?;
    let info: serde_json::Value = serde_json::from_slice(&bytes).map_err(err)?;
    if info["name"] != "vite"
        || !info["version"]
            .as_str()
            .is_some_and(|v| v.starts_with("8."))
        || !vite.join("dist/node/index.js").is_file()
        || dir
            .join("node_modules/.bin/vite")
            .canonicalize()
            .map_err(|_| missing)?
            != vite.join("bin/vite.js")
    {
        return Err(missing.into());
    }
    for ancestor in dir.ancestors() {
        if ancestor
            .join("node_modules/.bin/node")
            .try_exists()
            .map_err(err)?
        {
            return Err("Un ejecutable node local ocultaría el proveedor elegido.".into());
        }
    }
    Ok((vite, bytes))
}
pub(super) fn inspect(p: &Project) -> Result<Inspection, String> {
    let dir = folder(p)?;
    let scripts = match scripts(&dir) {
        Ok(s) => s,
        Err(reason) => {
            return Ok(Inspection {
                project_id: p.id.clone(),
                scripts: vec![],
                providers: vec![],
                reason: Some(reason),
            })
        }
    };
    let providers = providers(&dir, None);
    let reason = if !scripts.iter().any(|s| s.supported) {
        Some("No hay un script Vite directo compatible.".into())
    } else if providers.is_empty() {
        Some("Se requiere Node 22.12 o posterior con npm en la misma instalación.".into())
    } else {
        vite(&dir).err()
    };
    Ok(Inspection {
        project_id: p.id.clone(),
        scripts,
        providers,
        reason,
    })
}
pub(super) fn validate(input: &RuntimeInput) -> Result<(), String> {
    if input.port < 1024 {
        return Err("Usa un puerto entre 1024 y 65535.".into());
    }
    if let Some(proxy) = &input.proxy {
        let d = &proxy.domain;
        if proxy.port < 1024
            || proxy.port == input.port
            || d.len() > 253
            || !(d.ends_with(".localhost") || d.ends_with(".test"))
            || !d.split('.').all(|l| {
                !l.is_empty()
                    && l.len() <= 63
                    && !l.starts_with('-')
                    && !l.ends_with('-')
                    && l.bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
            })
        {
            return Err("Dominio o puerto de proxy inválido.".into());
        }
    }
    Ok(())
}
pub(super) fn plan(
    private: &Path,
    id: &str,
    dir: &Path,
    input: RuntimeInput,
) -> Result<Plan, String> {
    validate(&input)?;
    let provider = providers(dir, Some(&input.provider_id))
        .pop()
        .ok_or("Proveedor Node/npm no disponible.")?;
    reviewed_plan(private, id, dir, input, provider)
}

fn executable_hash(path: &Path) -> Result<String, String> {
    let mut options = fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    let file = options.open(path).map_err(err)?;
    let metadata = file.metadata().map_err(err)?;
    let limit = 512 * MIB;
    if !metadata.is_file() || metadata.len() > limit {
        return Err("Ejecutable no regular o demasiado grande.".into());
    }
    let mut hash = Sha256::new();
    let mut file = file.take(limit + 1);
    let mut buffer = [0; 65536];
    loop {
        let n = file.read(&mut buffer).map_err(err)?;
        if n == 0 {
            break;
        }
        hash.update(&buffer[..n]);
    }
    if file.limit() == 0 {
        return Err("El ejecutable supera el límite.".into());
    }
    Ok(format!("{:x}", hash.finalize()))
}

pub(super) fn reviewed_plan(
    private: &Path,
    id: &str,
    dir: &Path,
    input: RuntimeInput,
    provider: ProviderView,
) -> Result<Plan, String> {
    let (vite, vite_bytes) = vite(dir)?;
    let package = package(dir)?;
    if !parse(&package)?
        .iter()
        .any(|s| s.name == input.script && s.supported)
    {
        return Err("Script incompatible o modificado.".into());
    }
    let mut hashes = BTreeMap::from([
        ("package.json", digest(package)),
        ("node_modules/vite/package.json", digest(vite_bytes)),
        (
            "node_modules/vite/bin/vite.js",
            executable_hash(&vite.join("bin/vite.js"))?,
        ),
        (
            "node_modules/vite/dist/node/index.js",
            executable_hash(&vite.join("dist/node/index.js"))?,
        ),
    ]);
    for name in CONFIG.into_iter().chain(LOCK).chain([".npmrc"]) {
        if let Some(bytes) = read(
            &dir.join(name),
            if LOCK.contains(&name) { 8 * MIB } else { MIB },
        )? {
            hashes.insert(name, digest(bytes));
        }
    }
    let argv = vec![
        provider.node.clone(),
        provider.npm.clone(),
        "--prefix".into(),
        string(dir)?,
        "--userconfig=/dev/null".into(),
        "--offline".into(),
        "--ignore-scripts".into(),
        "--workspaces=false".into(),
        "--script-shell=/bin/sh".into(),
        "run".into(),
        input.script.clone(),
        "--".into(),
        "--host".into(),
        "127.0.0.1".into(),
        "--port".into(),
        input.port.to_string(),
        "--strictPort".into(),
        "--config".into(),
        string(&private.join("vite.mjs"))?,
        "--configLoader".into(),
        "native".into(),
    ];
    let revision = digest(
        serde_json::to_vec(&(
            id,
            dir,
            vite,
            &provider,
            executable_hash(Path::new(&provider.node))?,
            executable_hash(Path::new(&provider.npm))?,
            &input,
            &argv,
            &hashes,
            supervisor::WRAPPER,
        ))
        .map_err(err)?,
    );
    Ok(Plan {
        project_id: id.into(),
        input,
        revision,
        argv,
        node: provider.node,
        npm: provider.npm,
        reviewed_files: hashes.keys().map(|s| s.to_string()).collect(),
    })
}
