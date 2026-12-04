use super::*;
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
#[cfg(unix)]
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

pub(super) fn verify(path: &Path, size: u64, expected: &str) -> Result<(), String> {
    if expected.len() != 64 || !expected.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("SHA256 de catálogo inválido.".into());
    }
    let mut file = std::fs::File::open(path).map_err(io_error)?;
    if file.metadata().map_err(io_error)?.len() != size {
        return Err("La descarga está incompleta o tiene tamaño incorrecto.".into());
    }
    let mut hasher = Sha256::new();
    let mut buffer = [0; 65536];
    loop {
        let n = file.read(&mut buffer).map_err(io_error)?;
        if n == 0 {
            break;
        }
        hasher.update(&buffer[..n]);
    }
    if format!("{:x}", hasher.finalize()) != expected.to_ascii_lowercase() {
        return Err("El SHA256 no coincide. No se extrajo ni ejecutó el paquete.".into());
    }
    Ok(())
}
pub(super) fn relative_path(path: &Path, prefix: &str) -> Result<PathBuf, String> {
    let mut clean = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::Normal(p) => {
                let s = p.to_str().ok_or("Ruta no UTF-8 en el paquete.")?;
                if s.contains(['\\', '\0', '\r', '\n']) {
                    return Err("Ruta insegura en el paquete.".into());
                }
                clean.push(p)
            }
            _ => return Err("El paquete intenta salir del destino privado.".into()),
        }
    }
    if prefix.is_empty() {
        return Ok(clean);
    }
    clean
        .strip_prefix(prefix)
        .map(Path::to_path_buf)
        .map_err(|_| "Raíz del paquete distinta al catálogo.".into())
}
fn link_target(path: &Path, target: &Path) -> Result<PathBuf, String> {
    if target.is_absolute() {
        return Err("Enlace absoluto en el paquete.".into());
    }
    let mut resolved = path.parent().unwrap_or(Path::new("")).to_path_buf();
    for part in target.components() {
        match part {
            Component::CurDir => {}
            Component::Normal(p) => {
                let s = p.to_str().ok_or("Enlace no UTF-8.")?;
                if s.contains(['\\', '\0', '\r', '\n']) {
                    return Err("Enlace inseguro.".into());
                }
                resolved.push(p)
            }
            Component::ParentDir => {
                if !resolved.pop() {
                    return Err("Enlace fuera del paquete.".into());
                }
            }
            _ => return Err("Enlace fuera del paquete.".into()),
        }
    }
    Ok(resolved)
}
pub(super) fn extract(
    path: &Path,
    dest: &Path,
    prefix: &str,
    max: u64,
    cancel: &AtomicBool,
) -> Result<(), String> {
    private_existing(dest)?;
    let file = std::fs::File::open(path).map_err(io_error)?;
    let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(file));
    let mut seen = HashSet::new();
    let mut directories = HashSet::new();
    let mut links = HashMap::new();
    let mut hardlinks = HashMap::new();
    let mut expanded = 0u64;
    let mut count = 0;
    for result in archive.entries().map_err(io_error)? {
        if cancel.load(Ordering::SeqCst) {
            return Err("Instalación cancelada.".into());
        }
        count += 1;
        if count > 50000 {
            return Err("El archivo supera el límite de entradas.".into());
        }
        let mut entry = result.map_err(io_error)?;
        let rel = relative_path(&entry.path().map_err(io_error)?, prefix)?;
        if rel.as_os_str().is_empty() {
            if !entry.header().entry_type().is_dir() {
                return Err("Entrada de raíz inválida.".into());
            }
            continue;
        }
        let kind = entry.header().entry_type();
        if !seen.insert(rel.clone()) {
            if kind.is_dir() && directories.contains(&rel) {
                continue;
            }
            return Err("El paquete contiene archivos/enlaces duplicados.".into());
        }
        if kind.is_dir() {
            directories.insert(rel.clone());
        }
        let target = dest.join(&rel);
        if kind.is_symlink() {
            let value = entry
                .link_name()
                .map_err(io_error)?
                .ok_or("Enlace sin destino.")?
                .into_owned();
            link_target(&rel, &value)?;
            links.insert(rel, value);
            continue;
        }
        if kind.is_hard_link() {
            if entry.header().size().map_err(io_error)? != 0 {
                return Err("Hardlink con contenido no permitido.".into());
            }
            let value = entry
                .link_name()
                .map_err(io_error)?
                .ok_or("Hardlink sin destino.")?
                .into_owned();
            hardlinks.insert(rel, relative_path(&value, prefix)?);
            continue;
        }
        if !kind.is_file() && !kind.is_dir() {
            return Err(
                "El paquete contiene un dispositivo, hardlink u otro tipo no permitido.".into(),
            );
        }
        ensure_parents(dest, target.parent().ok_or("Ruta inválida.")?)?;
        if kind.is_dir() {
            directory(&target)?;
            continue;
        }
        let size = entry.header().size().map_err(io_error)?;
        expanded = expanded
            .checked_add(size)
            .ok_or("Tamaño de paquete inválido.")?;
        if expanded > max || size > 800_000_000 {
            return Err("El paquete supera el espacio de expansión permitido.".into());
        }
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        options.mode(0o600).custom_flags(libc::O_NOFOLLOW);
        let mut output = options.open(&target).map_err(io_error)?;
        let mut remaining = size;
        let mut bytes = [0; 65536];
        while remaining > 0 {
            if cancel.load(Ordering::SeqCst) {
                return Err("Instalación cancelada.".into());
            }
            let n = entry.read(&mut bytes).map_err(io_error)?;
            if n == 0 {
                return Err("Contenido truncado en el paquete.".into());
            }
            output.write_all(&bytes[..n]).map_err(io_error)?;
            remaining = remaining.checked_sub(n as u64).ok_or("Tamaño inválido.")?;
        }
        #[cfg(unix)]
        output
            .set_permissions(fs::Permissions::from_mode(
                if entry.header().mode().map_err(io_error)? & 0o111 != 0 {
                    0o700
                } else {
                    0o600
                },
            ))
            .map_err(io_error)?;
    }
    // Internal tar hardlinks are copied into independent files, never linked to an external inode.
    for (rel, target) in &hardlinks {
        if cancel.load(Ordering::SeqCst) {
            return Err("Instalación cancelada.".into());
        }
        let mut target = target.clone();
        let mut visited = HashSet::new();
        while let Some(next) = hardlinks.get(&target) {
            if !visited.insert(target.clone()) || visited.len() > 64 {
                return Err("Ciclo de hardlinks en el paquete.".into());
            }
            target = next.clone();
        }
        if links.contains_key(&target) {
            return Err("Hardlink hacia enlace simbólico no permitido.".into());
        }
        let source = dest.join(&target);
        let meta = fs::symlink_metadata(&source).map_err(io_error)?;
        if !meta.is_file() || meta.file_type().is_symlink() {
            return Err("Destino de hardlink no regular.".into());
        }
        expanded = expanded.checked_add(meta.len()).ok_or("Tamaño inválido.")?;
        if expanded > max {
            return Err("Expansión excesiva por hardlinks.".into());
        }
        let target = dest.join(rel);
        ensure_parents(dest, target.parent().ok_or("Ruta inválida.")?)?;
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        options.mode(0o600).custom_flags(libc::O_NOFOLLOW);
        let mut file = options.open(target).map_err(io_error)?;
        let mut input = fs::File::open(source).map_err(io_error)?;
        std::io::copy(&mut input, &mut file).map_err(io_error)?;
        #[cfg(unix)]
        file.set_permissions(fs::Permissions::from_mode(
            if meta.permissions().mode() & 0o111 != 0 {
                0o700
            } else {
                0o600
            },
        ))
        .map_err(io_error)?;
    }
    // Validate the complete graph first. No archive member is written through a symlink.
    for (rel, target) in &links {
        let mut path = link_target(rel, target)?;
        let mut visited = HashSet::new();
        loop {
            if !visited.insert(path.clone()) || visited.len() > 64 {
                return Err("Ciclo de enlaces en el paquete.".into());
            }
            // A directory may itself be an internal link. Resolve each prefix too.
            let mut next = None;
            let mut cursor = PathBuf::new();
            for part in path.components() {
                cursor.push(part.as_os_str());
                if let Some(link) = links.get(&cursor) {
                    let rest = path.strip_prefix(&cursor).map_err(io_error)?;
                    let resolved = link_target(&cursor, link)?;
                    next = Some(if rest.as_os_str().is_empty() {
                        resolved
                    } else {
                        resolved.join(rest)
                    });
                    break;
                }
            }
            if let Some(p) = next {
                path = p;
            } else {
                break;
            }
        }
        if !dest.join(&path).exists() {
            return Err(format!(
                "Enlace a un archivo ausente en el paquete: {} -> {}",
                rel.display(),
                path.display()
            ));
        }
    }
    #[cfg(unix)]
    for (rel, target) in &links {
        let path = dest.join(rel);
        ensure_parents(dest, path.parent().ok_or("Enlace inválido.")?)?;
        std::os::unix::fs::symlink(target, &path).map_err(io_error)?;
    }
    #[cfg(not(unix))]
    if !links.is_empty() {
        return Err("Enlaces no soportados en esta plataforma.".into());
    }
    // Force gzip checksum/trailer validation; tar iteration stops at its own end marker.
    let mut decoder = archive.into_inner();
    let mut trailing = Vec::new();
    std::io::Read::by_ref(&mut decoder)
        .take(1048577)
        .read_to_end(&mut trailing)
        .map_err(io_error)?;
    if trailing.len() > 1048576 || trailing.iter().any(|b| *b != 0) {
        return Err("Datos adicionales no permitidos en el archivo.".into());
    }
    Ok(())
}
fn ensure_parents(root: &Path, path: &Path) -> Result<(), String> {
    let rel = path.strip_prefix(root).map_err(io_error)?;
    let mut p = root.to_owned();
    for part in rel.components() {
        p.push(part.as_os_str());
        directory(&p)?;
    }
    Ok(())
}
pub(super) fn architecture(path: &Path) -> Result<(), String> {
    let mut header = [0; 32];
    std::fs::File::open(path)
        .map_err(io_error)?
        .read_exact(&mut header)
        .map_err(io_error)?;
    let cpu = if cfg!(target_arch = "aarch64") {
        0x0100000cu32
    } else {
        0x01000007
    };
    let valid = if cfg!(target_os = "macos") {
        if header[..4] == [0xcf, 0xfa, 0xed, 0xfe] {
            u32::from_le_bytes(header[4..8].try_into().unwrap()) == cpu
        } else if header[..4] == [0xca, 0xfe, 0xba, 0xbe] {
            let count = u32::from_be_bytes(header[4..8].try_into().unwrap());
            if count > 8 {
                return Err("Binario universal inválido.".into());
            }
            let mut file = std::fs::File::open(path).map_err(io_error)?;
            let mut data = vec![0; 8 + count as usize * 20];
            file.read_exact(&mut data).map_err(io_error)?;
            (0..count as usize).any(|i| {
                u32::from_be_bytes(data[8 + i * 20..12 + i * 20].try_into().unwrap()) == cpu
            })
        } else {
            false
        }
    } else {
        header[..4] == [0x7f, b'E', b'L', b'F']
            && header[4] == 2
            && header[5] == 1
            && u16::from_le_bytes([header[18], header[19]])
                == if cfg!(target_arch = "aarch64") {
                    183
                } else {
                    62
                }
    };
    if !valid {
        return Err("El ejecutable no corresponde a esta plataforma/arquitectura.".into());
    }
    Ok(())
}
