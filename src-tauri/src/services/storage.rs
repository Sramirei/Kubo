use super::*;
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
#[cfg(unix)]
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};

pub(crate) fn private_existing(path: &Path) -> Result<(), String> {
    if cfg!(windows) {
        return Err("Los servicios propios todavía no están disponibles en Windows.".into());
    }
    let m = fs::symlink_metadata(path).map_err(error)?;
    #[cfg(unix)]
    if m.uid() != unsafe { libc::geteuid() } || m.mode() & 0o077 != 0 {
        return Err("El directorio debe ser privado del usuario actual.".into());
    }
    if m.file_type().is_symlink() || !m.is_dir() {
        return Err("No se permiten enlaces ni directorios externos.".into());
    }
    Ok(())
}
pub(crate) fn directory(path: &Path) -> Result<(), String> {
    if cfg!(windows) {
        return Err("Los servicios propios todavía no están disponibles en Windows.".into());
    }
    if !path.try_exists().map_err(error)? {
        // symlink_metadata catches dangling symlinks too.
        if fs::symlink_metadata(path).is_ok() {
            return Err("No se permiten enlaces.".into());
        }
        let builder = fs::DirBuilder::new();
        #[cfg(unix)]
        let mut builder = builder;
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        builder.create(path).map_err(error)?;
    }
    private_existing(path)
}
pub(crate) fn regular(path: &Path) -> Result<(), String> {
    let m = fs::symlink_metadata(path).map_err(error)?;
    if !m.is_file() || m.file_type().is_symlink() {
        return Err("Archivo privado inválido.".into());
    }
    #[cfg(unix)]
    if m.uid() != unsafe { libc::geteuid() } || m.mode() & 0o077 != 0 {
        return Err("Archivo con permisos inseguros.".into());
    }
    Ok(())
}
pub(crate) fn read(path: &Path) -> Result<Vec<u8>, String> {
    regular(path)?;
    let mut result = Vec::new();
    let mut opts = OpenOptions::new();
    opts.read(true);
    #[cfg(unix)]
    opts.custom_flags(libc::O_NOFOLLOW);
    opts.open(path)
        .map_err(error)?
        .take(65537)
        .read_to_end(&mut result)
        .map_err(error)?;
    if result.len() > 65536 {
        return Err("Archivo demasiado grande.".into());
    }
    Ok(result)
}
pub(crate) fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if fs::symlink_metadata(path).is_ok() {
        regular(path)?;
    }
    let parent = path.parent().ok_or("Ruta inválida.")?;
    private_existing(parent)?;
    let mut tmp = tempfile::NamedTempFile::new_in(parent).map_err(error)?;
    #[cfg(unix)]
    tmp.as_file()
        .set_permissions(fs::Permissions::from_mode(0o600))
        .map_err(error)?;
    tmp.write_all(bytes).map_err(error)?;
    tmp.as_file().sync_all().map_err(error)?;
    tmp.persist(path).map_err(error)?;
    Ok(())
}
pub(crate) fn config(root: &Path, id: &str) -> Result<Config, String> {
    let f = folder(root, id)?;
    let c: Config = serde_json::from_slice(&read(&f.join("config.json"))?).map_err(error)?;
    validate(&c)?;
    if c.id != id {
        return Err("La configuración cambió de identidad.".into());
    }
    Ok(c)
}
#[cfg(unix)]
pub(crate) fn socket(root: &Path, id: &str) -> Result<PathBuf, String> {
    valid_id(id)?;
    // Root-specific random ID avoids reusing sockets belonging to another registry.
    let base = PathBuf::from("/tmp")
        .canonicalize()
        .map_err(error)?
        .join(format!("kubo-services-{}", unsafe { libc::geteuid() }));
    directory(&base)?;
    let path = base.join(id);
    directory(&path)?;
    let _ = root;
    Ok(path)
}
#[cfg(windows)]
pub(crate) fn socket(_root: &Path, _id: &str) -> Result<PathBuf, String> {
    Err("Los sockets de servicios propios todavía no están disponibles en Windows.".into())
}
/// A retained kernel lease prevents competing app processes from rewriting snapshots.
pub(crate) fn lease(root: &Path) -> Result<Lease, String> {
    let path = root.join("registry.lock");
    if fs::symlink_metadata(&path).is_ok() {
        regular(&path)?;
    }
    let mut opts = OpenOptions::new();
    opts.read(true).write(true).create(true);
    #[cfg(unix)]
    opts.mode(0o600).custom_flags(libc::O_NOFOLLOW);
    let file = opts.open(&path).map_err(error)?;
    regular(&path)?;
    #[cfg(unix)]
    {
        use std::os::fd::AsRawFd;
        if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
            return Err("Otra instancia de Kubo está usando estos servicios. Utiliza esa ventana o ciérrala y vuelve a abrir Kubo.".into());
        }
    }
    Ok(Lease(file))
}

#[cfg(unix)]
#[test]
fn lease_lifetime_follows_owner_even_with_a_duplicated_descriptor() {
    use std::os::fd::{AsRawFd, FromRawFd};
    let temp = tempfile::tempdir().unwrap();
    let guard = lease(temp.path()).unwrap();
    // A concurrent fork may temporarily retain an open-file-description before exec.
    let fd = unsafe { libc::dup(guard.as_raw_fd()) };
    assert!(fd >= 0);
    let duplicate = unsafe { fs::File::from_raw_fd(fd) };
    assert!(lease(temp.path()).is_err());
    drop(guard);
    let next = lease(temp.path()).expect("the dropped owner must release its lease");
    drop(duplicate);
    drop(next);
}

pub(crate) struct Lease(fs::File);
#[cfg(unix)]
impl std::os::fd::AsRawFd for Lease {
    fn as_raw_fd(&self) -> std::os::fd::RawFd {
        std::os::fd::AsRawFd::as_raw_fd(&self.0)
    }
}
impl Drop for Lease {
    fn drop(&mut self) {
        // The file also retains its lifetime on platforms where managers are unavailable.
        let _ = &self.0;
        #[cfg(unix)]
        {
            use std::os::fd::AsRawFd;
            unsafe {
                libc::flock(self.0.as_raw_fd(), libc::LOCK_UN);
            }
        }
    }
}
