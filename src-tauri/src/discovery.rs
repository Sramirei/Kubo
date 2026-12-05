use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct SearchDirectory {
    pub path: PathBuf,
    pub source: &'static str,
}

pub fn environment_directories() -> Vec<SearchDirectory> {
    let home =
        std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from);
    #[cfg(windows)]
    let root = PathBuf::from(format!(
        "{}\\",
        std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into())
    ));
    #[cfg(not(windows))]
    let root = PathBuf::from("/");
    directories(
        std::env::consts::OS,
        home.as_deref(),
        &root,
        std::env::var_os("PATH").as_deref(),
    )
}

fn add(found: &mut Vec<SearchDirectory>, path: PathBuf, source: &'static str) {
    if path.is_absolute() && path.is_dir() && !found.iter().any(|item| item.path == path) {
        found.push(SearchDirectory { path, source });
    }
}

fn version_key(path: &Path) -> Vec<u64> {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .split(|character: char| !character.is_ascii_digit())
        .filter_map(|part| part.parse().ok())
        .collect()
}

fn versions(found: &mut Vec<SearchDirectory>, root: &Path, suffix: &str, source: &'static str) {
    if let Ok(entries) = std::fs::read_dir(root) {
        let mut children: Vec<_> = entries
            .take(128)
            .flatten()
            .map(|entry| entry.path())
            .collect();
        children.sort_by_key(|path| std::cmp::Reverse((version_key(path), path.clone())));
        for child in children {
            add(found, child.join(suffix), source);
        }
    }
}

pub fn directories(
    platform: &str,
    home: Option<&Path>,
    root: &Path,
    path: Option<&std::ffi::OsStr>,
) -> Vec<SearchDirectory> {
    let mut found = Vec::new();
    if platform == "macos" {
        for directory in [
            "Applications/XAMPP/xamppfiles/bin",
            "Applications/XAMPP/xamppfiles/sbin",
        ] {
            add(&mut found, root.join(directory), "XAMPP");
        }
        versions(
            &mut found,
            &root.join("Library/PostgreSQL"),
            "bin",
            "PostgreSQL (instalador)",
        );
        versions(
            &mut found,
            &root.join("Applications/Postgres.app/Contents/Versions"),
            "bin",
            "Postgres.app",
        );
    } else if platform == "linux" {
        for directory in ["opt/lampp/bin", "opt/lampp/sbin"] {
            add(&mut found, root.join(directory), "XAMPP");
        }
        versions(
            &mut found,
            &root.join("usr/lib/postgresql"),
            "bin",
            "PostgreSQL (sistema)",
        );
    }
    if platform == "windows" {
        for dir in ["xampp/apache/bin", "xampp/php", "xampp/mysql/bin"] {
            add(&mut found, root.join(dir), "XAMPP");
        }
        for (dir, suffix) in [
            ("apache", "bin"),
            ("php", ""),
            ("mysql", "bin"),
            ("postgresql", "bin"),
            ("nodejs", ""),
            ("python", ""),
        ] {
            versions(
                &mut found,
                &root.join("laragon/bin").join(dir),
                suffix,
                "Laragon",
            );
        }
        versions(
            &mut found,
            &root.join("Program Files/PostgreSQL"),
            "bin",
            "PostgreSQL (instalador)",
        );
        versions(
            &mut found,
            &root.join("Program Files/MySQL"),
            "bin",
            "MySQL (instalador)",
        );
        versions(
            &mut found,
            &root.join("Program Files/MongoDB/Server"),
            "bin",
            "MongoDB (instalador)",
        );
        add(
            &mut found,
            root.join("Program Files/nodejs"),
            "Node.js (instalador)",
        );
        if let Some(home) = home {
            versions(
                &mut found,
                &home.join("AppData/Local/Programs/Python"),
                "",
                "Python (instalador)",
            );
        }
    }
    if let Some(path) = path {
        for directory in std::env::split_paths(path)
            .filter(|path| path.is_absolute())
            .take(128)
        {
            let source = if directory.to_string_lossy().contains("/.nvm/") {
                "NVM"
            } else {
                "PATH"
            };
            add(&mut found, directory, source);
        }
    }
    if platform == "windows" {
        return found;
    }
    if let Some(home) = home.filter(|path| path.is_absolute()) {
        versions(&mut found, &home.join(".nvm/versions/node"), "bin", "NVM");
        for base in [
            ".local/share/fnm/node-versions",
            "Library/Application Support/fnm/node-versions",
        ] {
            versions(&mut found, &home.join(base), "installation/bin", "FNM");
        }
        for tool in ["node", "php", "python"] {
            versions(
                &mut found,
                &home.join(".local/share/mise/installs").join(tool),
                "bin",
                "Mise",
            );
        }
        for tool in ["nodejs", "php", "python"] {
            versions(
                &mut found,
                &home.join(".asdf/installs").join(tool),
                "bin",
                "asdf",
            );
        }
        add(&mut found, home.join(".local/bin"), "Usuario");
    }
    for directory in [
        "opt/homebrew/bin",
        "opt/homebrew/sbin",
        "usr/local/bin",
        "usr/local/sbin",
        "usr/bin",
        "usr/sbin",
        "bin",
        "sbin",
    ] {
        let source = if directory.starts_with("opt/homebrew") {
            "Homebrew"
        } else {
            "Sistema"
        };
        add(&mut found, root.join(directory), source);
    }
    for base in ["opt/homebrew/opt", "usr/local/opt"] {
        if let Ok(entries) = std::fs::read_dir(root.join(base)) {
            let mut providers: Vec<_> = entries
                .take(256)
                .flatten()
                .map(|entry| entry.path())
                .filter(|path| {
                    let name = path.file_name().unwrap_or_default().to_string_lossy();
                    [
                        "node",
                        "php",
                        "postgresql",
                        "mysql",
                        "mariadb",
                        "mongodb",
                        "python",
                        "libpq",
                    ]
                    .iter()
                    .any(|prefix| name.starts_with(prefix))
                })
                .collect();
            providers.sort_by_key(|path| std::cmp::Reverse((version_key(path), path.clone())));
            for provider in providers {
                add(&mut found, provider.join("bin"), "Homebrew");
                add(&mut found, provider.join("sbin"), "Homebrew");
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn windows_discovers_existing_xampp_laragon_and_versioned_postgres() {
        let fixture = Fixture::new();
        let xampp = fixture.directory("xampp/php");
        let apache = fixture.directory("laragon/bin/apache/httpd-2.4.65/bin");
        let pg = fixture.directory("Program Files/PostgreSQL/18/bin");
        fixture.directory("usr/bin");
        let found = directories("windows", None, &fixture.0, None);
        for (path, source) in [
            (xampp, "XAMPP"),
            (apache, "Laragon"),
            (pg, "PostgreSQL (instalador)"),
        ] {
            assert!(
                found
                    .iter()
                    .any(|item| item.path == path && item.source == source),
                "Missing {source}"
            );
        }
        assert!(!found
            .iter()
            .any(|item| item.path == fixture.0.join("usr/bin")));
    }
    use std::sync::atomic::{AtomicUsize, Ordering};
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "kubo-providers-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            std::fs::create_dir(&path).unwrap();
            Self(path)
        }
        fn directory(&self, path: &str) -> PathBuf {
            let target = self.0.join(path);
            std::fs::create_dir_all(&target).unwrap();
            target
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn discovers_xampp_installer_postgres_and_nvm_without_shell_path() {
        let fixture = Fixture::new();
        let xampp = fixture.directory("Applications/XAMPP/xamppfiles/bin");
        let postgres = fixture.directory("Library/PostgreSQL/18/bin");
        let home = fixture.directory("home");
        let node = fixture.directory("home/.nvm/versions/node/v22.23.2/bin");
        let found = directories("macos", Some(&home), &fixture.0, None);
        for (path, source) in [
            (xampp, "XAMPP"),
            (postgres, "PostgreSQL (instalador)"),
            (node, "NVM"),
        ] {
            assert!(
                found
                    .iter()
                    .any(|item| item.path == path && item.source == source),
                "Missing {source}"
            );
        }
    }

    #[test]
    fn ignores_relative_path_entries_and_orders_versions_numerically() {
        let fixture = Fixture::new();
        let home = fixture.directory("home");
        fixture.directory("home/.nvm/versions/node/v9.0.0/bin");
        let newest = fixture.directory("home/.nvm/versions/node/v22.0.0/bin");
        let path = std::ffi::OsStr::new(".:relative:");
        let found = directories("macos", Some(&home), &fixture.0, Some(path));
        assert!(found.iter().all(|item| item.path.is_absolute()));
        assert_eq!(
            found.iter().find(|item| item.source == "NVM").unwrap().path,
            newest
        );
    }

    #[test]
    fn discovers_linux_lampp_and_postgres_versioned_bins() {
        let fixture = Fixture::new();
        let lampp = fixture.directory("opt/lampp/sbin");
        let pg = fixture.directory("usr/lib/postgresql/17/bin");
        let found = directories("linux", None, &fixture.0, None);
        assert!(found
            .iter()
            .any(|item| item.path == lampp && item.source == "XAMPP"));
        assert!(found.iter().any(|item| item.path == pg));
    }
}
