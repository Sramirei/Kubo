use super::*;
use std::fs;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Mutex,
};
pub struct Store {
    root: PathBuf,
    _lease: crate::services::storage::Lease,
    operation: Mutex<()>,
}
impl Store {
    pub fn new(root: PathBuf) -> Result<Self, String> {
        if cfg!(windows) {
            return Err(
                "La preparación de componentes propios todavía no está disponible en Windows."
                    .into(),
            );
        }
        let parent = root
            .parent()
            .ok_or("Ruta de instalación inválida.")?
            .canonicalize()
            .map_err(io_error)?;
        let root = parent.join(root.file_name().ok_or("Ruta inválida.")?);
        directory(&root)?;
        let marker = root.join("owner");
        if !marker.exists() {
            if fs::read_dir(&root).map_err(io_error)?.next().is_some() {
                return Err("No se adopta una carpeta de componentes ajena.".into());
            }
            write(&marker, b"kubo-components-v1")?;
        }
        check_root(&root)?;
        let guard = lease(&root)?;
        directory(&root.join("staging"))?;
        // Only this namespace, under our exclusive lease; never touch published packages/data.
        for item in fs::read_dir(root.join("staging")).map_err(io_error)? {
            let item = item.map_err(io_error)?;
            let name = item.file_name().to_string_lossy().into_owned();
            if name.starts_with("install-") {
                private_existing(&item.path())?;
                if read(&item.path().join("owner")).as_deref() == Ok(b"kubo-staging-v1") {
                    fs::remove_dir_all(item.path()).map_err(io_error)?;
                }
            }
        }
        Ok(Self {
            root,
            _lease: guard,
            operation: Mutex::new(()),
        })
    }
    pub fn root(&self) -> &Path {
        &self.root
    }
    pub fn packages(&self) -> Vec<Package> {
        catalog::packages()
            .into_iter()
            .filter(|p| p.platform == std::env::consts::OS && p.arch == std::env::consts::ARCH)
            .collect()
    }
    pub fn installed(&self, id: &str) -> Result<Option<PathBuf>, String> {
        installed_at(&self.root, id)
    }
    pub fn install(
        &self,
        id: &str,
        bundle: Option<&Path>,
        cancel: &AtomicBool,
        mut progress: impl FnMut(&str, u64, u64),
    ) -> Result<PathBuf, String> {
        let _gate = self
            .operation
            .try_lock()
            .map_err(|_| "Otra instalación sigue en curso.")?;
        let p = catalog::find(id)?;
        if let Some(path) = self.installed(id)? {
            progress("installed", p.size, p.size);
            return Ok(path);
        }
        self.install_package(&p, bundle, cancel, &mut progress)
    }
    pub(super) fn install_package(
        &self,
        p: &Package,
        bundle: Option<&Path>,
        cancel: &AtomicBool,
        progress: &mut impl FnMut(&str, u64, u64),
    ) -> Result<PathBuf, String> {
        check_root(&self.root)?;
        if cancel.load(Ordering::SeqCst) {
            return Err("Instalación cancelada.".into());
        }
        available_space(
            &self.root,
            p.max_expanded
                .saturating_add(p.size)
                .saturating_add(64 * 1024 * 1024),
        )?;
        let stage = tempfile::Builder::new()
            .prefix("install-")
            .tempdir_in(self.root.join("staging"))
            .map_err(io_error)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(stage.path(), fs::Permissions::from_mode(0o700))
                .map_err(io_error)?;
        }
        write(&stage.path().join("owner"), b"kubo-staging-v1")?;
        let archive = stage.path().join("archive.tar.gz");
        download::download(p, &archive, bundle, cancel, |bytes| {
            progress("downloading", bytes, p.size)
        })?;
        if cancel.load(Ordering::SeqCst) {
            return Err("Instalación cancelada.".into());
        }
        progress("verifying", p.size, p.size);
        let payload = stage.path().join("payload");
        directory(&payload)?;
        progress("extracting", 0, 0);
        archive::extract(&archive, &payload, &p.strip_prefix, p.max_expanded, cancel)?;
        progress("checking", 0, 0);
        validate_programs(p, &payload, cancel)?;
        write(
            &payload.join(".kubo-component.json"),
            &serde_json::to_vec(p).map_err(io_error)?,
        )?;
        if cancel.load(Ordering::SeqCst) {
            return Err("Instalación cancelada.".into());
        }
        let target = self.root.join(&p.id);
        if fs::symlink_metadata(&target).is_ok() {
            return Err("El destino ya existe. No se reemplazaron sus archivos.".into());
        }
        fs::rename(&payload, &target).map_err(io_error)?;
        progress("installed", p.size, p.size);
        Ok(target)
    }
}
fn receipt_at(root: &Path, id: &str) -> Result<Option<(Package, PathBuf)>, String> {
    check_root(root)?;
    if id.is_empty()
        || id.len() > 160
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.')
    {
        return Err("ID de componente inválido.".into());
    }
    let path = root.join(id);
    if fs::symlink_metadata(&path).is_err() {
        return Ok(None);
    }
    private_existing(&path)?;
    let receipt: Package =
        serde_json::from_slice(&read(&path.join(".kubo-component.json"))?).map_err(io_error)?;
    let prefix = match receipt.role {
        Role::Web => "web-",
        Role::Mysql => "mysql-",
        Role::Postgres => "postgres-",
    };
    if receipt.id != id
        || !id.starts_with(prefix)
        || receipt.platform != std::env::consts::OS
        || receipt.arch != std::env::consts::ARCH
        || receipt.sha256.len() != 64
        || !receipt.sha256.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err("Recibo de componente inválido.".into());
    }
    Ok(Some((receipt, path)))
}
pub(crate) fn installed_packages(root: &Path) -> Vec<(Package, PathBuf)> {
    if check_root(root).is_err() {
        return Vec::new();
    }
    let Ok(entries) = fs::read_dir(root) else {
        return Vec::new();
    };
    entries
        .take(256)
        .flatten()
        .filter_map(|e| {
            receipt_at(root, &e.file_name().to_string_lossy())
                .ok()
                .flatten()
        })
        .collect()
}
pub(crate) fn installed_at(root: &Path, id: &str) -> Result<Option<PathBuf>, String> {
    let Some((receipt, path)) = receipt_at(root, id)? else {
        return Ok(None);
    };
    if let Ok(expected) = catalog::find(id) {
        if receipt.sha256 != expected.sha256
            || receipt.role != expected.role
            || receipt.version != expected.version
        {
            return Err(
                "Ya existe otra compilación. No se reemplazaron sus archivos ni datos.".into(),
            );
        }
    }
    Ok(Some(path))
}

fn check_root(root: &Path) -> Result<(), String> {
    private_existing(root)?;
    if root.canonicalize().map_err(io_error)? != root
        || read(&root.join("owner"))? != b"kubo-components-v1"
    {
        return Err("Raíz de componentes inválida.".into());
    }
    Ok(())
}
fn validate_programs(
    p: &Package,
    path: &Path,
    cancel: &std::sync::atomic::AtomicBool,
) -> Result<(), String> {
    let mysql_version = p.version.split('.').take(3).collect::<Vec<_>>().join(".");
    let programs: Vec<(&str, Vec<&str>, &str)> = match p.role {
        Role::Web => vec![
            ("apache/bin/httpd", vec!["-l"], "mod_proxy_fcgi.c"),
            ("apache/bin/httpd", vec!["-v"], "2.4.71"),
            ("php/bin/php", vec!["-n", "--version"], "8.4.28"),
            ("php/sbin/php-fpm", vec!["-n", "-v"], "8.4.28"),
        ],
        Role::Mysql => vec![
            (
                "bin/mysqld",
                vec!["--no-defaults", "--version"],
                &mysql_version,
            ),
            (
                "bin/mysql",
                vec!["--no-defaults", "--version"],
                &mysql_version,
            ),
        ],
        Role::Postgres => vec![
            ("bin/postgres", vec!["--version"], &p.version),
            ("bin/initdb", vec!["--version"], &p.version),
            ("bin/psql", vec!["--version"], &p.version),
        ],
    };
    for (rel, args, version) in programs {
        if cancel.load(std::sync::atomic::Ordering::SeqCst) {
            return Err("Instalación cancelada.".into());
        }
        let file = path.join(rel).canonicalize().map_err(io_error)?;
        if !file.starts_with(path) {
            return Err("Ejecutable fuera del paquete.".into());
        }
        regular(&file)?;
        archive::architecture(&file)?;
        let output = crate::probe::run(&file, &args, std::time::Duration::from_secs(15))
            .map_err(str::to_owned)?;
        if output.code != Some(0)
            || !format!("{}{}", output.stdout, output.stderr).contains(version)
        {
            return Err(format!(
                "No se verificó la versión del ejecutable {rel}, esperada {version}, estado {:?}: {} {}",output.code,output.stdout,output.stderr
            ));
        }
    }
    Ok(())
}
#[cfg(windows)]
fn available_space(_root: &Path, _required: u64) -> Result<(), String> {
    Err("La preparación de componentes propios todavía no está disponible en Windows.".into())
}
#[cfg(unix)]
fn available_space(root: &Path, required: u64) -> Result<(), String> {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        let path = std::ffi::CString::new(root.as_os_str().as_bytes()).map_err(io_error)?;
        let mut info = std::mem::MaybeUninit::<libc::statvfs>::uninit();
        if unsafe { libc::statvfs(path.as_ptr(), info.as_mut_ptr()) } != 0 {
            return Err("No se pudo comprobar el espacio libre.".into());
        }
        let info = unsafe { info.assume_init() };
        // statvfs fields differ between supported Unix ABIs.
        #[allow(clippy::unnecessary_cast)]
        let free = (info.f_bavail as u64).saturating_mul(info.f_frsize as u64);
        if free < required {
            return Err(format!(
                "Espacio insuficiente. Se necesitan al menos {} MiB libres para esta instalación.",
                required.div_ceil(1024 * 1024)
            ));
        }
    }
    Ok(())
}
