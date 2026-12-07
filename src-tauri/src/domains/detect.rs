//! Read-only discovery of local development domains that already exist on this computer.
//! Nothing here writes, elevates or starts a process. Files are read with size limits and the
//! result only describes what was found; importing a domain is a separate, explicit action.
use super::{validate_domain, DomainConfig};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Read;
use std::net::IpAddr;
use std::path::{Path, PathBuf};

const HOSTS_LIMIT: u64 = 8 * 1024 * 1024;
const CONFIG_LIMIT: u64 = 1024 * 1024;
const MAX_FILES: usize = 256;
const MAX_RESULTS: usize = 500;
const MAX_ORIGINS: usize = 8;
/// Names that usually mean "a development site", used to keep unrelated loopback entries
/// (ad-blocking lists, Docker helpers) out of the list unless a web server also defines them.
const DEV_TLDS: [&str; 6] = ["test", "localhost", "local", "dev", "lan", "loc"];

const HOSTS: &str = "hosts";
const APACHE: &str = "apache";
const NGINX: &str = "nginx";
const VALET: &str = "valet";

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DetectedDomain {
    pub domain: String,
    /// Where it was found: `hosts`, `apache`, `nginx` or `valet`.
    pub sources: Vec<String>,
    pub origin_files: Vec<String>,
    pub document_root: Option<String>,
    pub port: Option<u16>,
    pub address: Option<String>,
    /// Already registered in Kubo.
    pub managed: bool,
    /// The hosts file has the line Kubo itself writes for this name.
    pub kubo_hosts_line: bool,
    pub importable: bool,
    /// Name accepted by Kubo (`.test` or `.localhost`) to import this site under.
    pub import_name: String,
    pub note: Option<String>,
}
#[derive(Clone, Debug, Default, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DetectionReport {
    pub domains: Vec<DetectedDomain>,
    pub scanned: Vec<String>,
    pub warnings: Vec<String>,
}
#[derive(Clone, Debug, Default)]
pub(super) struct Locations {
    pub hosts: Option<PathBuf>,
    pub apache: Vec<PathBuf>,
    pub nginx: Vec<PathBuf>,
    pub valet: Vec<PathBuf>,
}
#[derive(Debug, PartialEq, Eq)]
pub(super) struct HostEntry {
    pub address: String,
    pub names: Vec<String>,
    pub owned: bool,
}
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Vhost {
    pub names: Vec<String>,
    pub root: Option<String>,
    pub port: Option<u16>,
}

pub(super) fn system_locations() -> Locations {
    let home =
        std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from);
    let mut found = Locations::default();
    if cfg!(windows) {
        let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
        found.hosts = Some(PathBuf::from(root).join("System32/drivers/etc/hosts"));
        found.apache = vec![
            PathBuf::from("C:\\xampp\\apache\\conf\\extra\\httpd-vhosts.conf"),
            PathBuf::from("C:\\laragon\\etc\\apache2\\sites-enabled"),
        ];
        found.nginx = vec![PathBuf::from("C:\\laragon\\etc\\nginx\\sites-enabled")];
    } else {
        found.hosts = Some(PathBuf::from("/etc/hosts"));
        found.apache = [
            "/Applications/XAMPP/xamppfiles/etc/extra/httpd-vhosts.conf",
            "/Applications/MAMP/conf/apache/extra/httpd-vhosts.conf",
            "/opt/homebrew/etc/httpd/extra/httpd-vhosts.conf",
            "/usr/local/etc/httpd/extra/httpd-vhosts.conf",
            "/etc/apache2/extra/httpd-vhosts.conf",
            "/opt/lampp/etc/extra/httpd-vhosts.conf",
            "/etc/apache2/sites-enabled",
            "/etc/httpd/conf.d",
        ]
        .map(PathBuf::from)
        .to_vec();
        found.nginx = [
            "/opt/homebrew/etc/nginx/servers",
            "/usr/local/etc/nginx/servers",
            "/etc/nginx/sites-enabled",
            "/etc/nginx/conf.d",
        ]
        .map(PathBuf::from)
        .to_vec();
    }
    if !cfg!(windows) {
        if let Some(home) = home {
            found.valet = vec![
                home.join(".config/valet"),
                home.join("Library/Application Support/Herd/config/valet"),
            ];
        }
    }
    found
}

fn read_text(path: &Path, limit: u64) -> Result<String, String> {
    let shown = path.display();
    let size = fs::metadata(path)
        .map_err(|_| format!("No se pudo leer {shown}."))?
        .len();
    if size > limit {
        return Err(format!("{shown} supera el límite de lectura y se omitió."));
    }
    let mut bytes = Vec::new();
    fs::File::open(path)
        .and_then(|file| file.take(limit).read_to_end(&mut bytes))
        .map_err(|_| format!("No se pudo leer {shown}."))?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}
/// Files named directly plus the regular files directly inside named folders.
fn limited_entries(entries: impl Iterator<Item = PathBuf>, limit: usize) -> (Vec<PathBuf>, bool) {
    let mut paths: Vec<_> = entries.take(limit + 1).collect();
    let truncated = paths.len() > limit;
    paths.truncate(limit);
    paths.sort();
    (paths, truncated)
}
fn expand(paths: &[PathBuf]) -> (Vec<PathBuf>, bool) {
    let mut files = Vec::new();
    let mut truncated = false;
    for path in paths {
        if path.is_dir() {
            let (inside, more) = fs::read_dir(path)
                .map(|entries| {
                    limited_entries(
                        entries.flatten().map(|entry| entry.path()),
                        MAX_FILES - files.len(),
                    )
                })
                .unwrap_or_default();
            truncated |= more;
            files.extend(inside.into_iter().filter(|file| file.is_file()));
        } else if path.is_file() {
            if files.len() == MAX_FILES {
                truncated = true;
                break;
            }
            files.push(path.clone());
        }
    }
    (files, truncated)
}

pub(super) fn clean_host(raw: &str) -> Option<String> {
    let name = raw.trim().trim_end_matches('.').to_ascii_lowercase();
    if name.is_empty()
        || name.len() > 253
        || name == "broadcasthost"
        || name == "localhost"
        || name == "_"
        || name.starts_with("localhost.")
        || name.starts_with("ip6-")
        || name.ends_with(".docker.internal")
        || name
            .split('.')
            .any(|label| label.is_empty() || label.len() > 63)
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.' || b == b'_')
    {
        return None;
    }
    Some(name)
}
fn dev_like(name: &str) -> bool {
    match name.rsplit_once('.') {
        None => true,
        Some((_, tld)) => DEV_TLDS.contains(&tld),
    }
}
fn is_placeholder(name: &str) -> bool {
    ["example.com", "example.net", "example.org"]
        .iter()
        .any(|suffix| name == *suffix || name.ends_with(&format!(".{suffix}")))
}

pub(super) fn parse_hosts(text: &str) -> impl Iterator<Item = HostEntry> + '_ {
    text.lines().filter_map(|line| {
        let owned = line.contains("# kubo-domain:");
        let body = line.split('#').next().unwrap_or("");
        let mut fields = body.split_whitespace();
        let address = fields.next()?;
        match address.parse::<IpAddr>() {
            Ok(ip) if ip.is_loopback() => {}
            _ => return None,
        }
        let names: Vec<String> = fields
            .filter_map(clean_host)
            .take(MAX_RESULTS + 1)
            .collect();
        if !names.is_empty() {
            Some(HostEntry {
                address: address.to_owned(),
                names,
                owned,
            })
        } else {
            None
        }
    })
}

fn strip_port(value: &str) -> &str {
    match value.rsplit_once(':') {
        Some((host, port)) if !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()) => host,
        _ => value,
    }
}
fn unquote(value: &str) -> &str {
    value.trim().trim_matches(|c| c == '"' || c == '\'')
}
pub(super) fn parse_apache(text: &str) -> Vec<Vhost> {
    let mut hosts = Vec::new();
    let mut current: Option<Vhost> = None;
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let lower = line.to_ascii_lowercase();
        if lower.starts_with("<virtualhost") {
            let args = line[12..].trim_end_matches('>').trim();
            let port = args
                .split_whitespace()
                .next()
                .and_then(|address| address.rsplit(':').next())
                .and_then(|value| value.parse::<u16>().ok());
            current = Some(Vhost {
                port,
                ..Vhost::default()
            });
            continue;
        }
        if lower.starts_with("</virtualhost") {
            if let Some(vhost) = current.take() {
                if !vhost.names.is_empty() {
                    hosts.push(vhost);
                }
            }
            continue;
        }
        let Some(vhost) = current.as_mut() else {
            continue;
        };
        let mut parts = line.splitn(2, char::is_whitespace);
        let key = parts.next().unwrap_or("").to_ascii_lowercase();
        let rest = parts.next().unwrap_or("").trim();
        match key.as_str() {
            "servername" => {
                if let Some(name) = clean_host(strip_port(unquote(rest))) {
                    vhost.names.insert(0, name);
                }
            }
            "serveralias" => vhost.names.extend(
                rest.split_whitespace()
                    .filter_map(|alias| clean_host(strip_port(unquote(alias)))),
            ),
            "documentroot" if vhost.root.is_none() => {
                let value = unquote(rest);
                if !value.is_empty() && value.len() <= 4096 {
                    vhost.root = Some(value.to_owned());
                }
            }
            _ => {}
        }
    }
    hosts
}

enum Piece {
    Statement(String),
    Open(String),
    Close,
}
fn nginx_pieces(text: &str) -> Vec<Piece> {
    let mut pieces = Vec::new();
    let mut buffer = String::new();
    let mut quote: Option<char> = None;
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        match (quote, c) {
            (Some(q), c) if c == q => {
                quote = None;
                buffer.push(c);
            }
            (Some(_), c) => buffer.push(c),
            (None, '"') | (None, '\'') => {
                quote = Some(c);
                buffer.push(c);
            }
            (None, '#') => {
                for skipped in chars.by_ref() {
                    if skipped == '\n' {
                        break;
                    }
                }
                buffer.push(' ');
            }
            (None, ';') => {
                let statement = buffer.trim().to_owned();
                if !statement.is_empty() {
                    pieces.push(Piece::Statement(statement));
                }
                buffer.clear();
            }
            (None, '{') => {
                pieces.push(Piece::Open(buffer.trim().to_owned()));
                buffer.clear();
            }
            (None, '}') => {
                let statement = buffer.trim().to_owned();
                if !statement.is_empty() {
                    pieces.push(Piece::Statement(statement));
                }
                buffer.clear();
                pieces.push(Piece::Close);
            }
            (None, '\n') | (None, '\r') | (None, '\t') => buffer.push(' '),
            (None, c) => buffer.push(c),
        }
    }
    pieces
}
fn nginx_port(argument: &str) -> Option<u16> {
    if argument.starts_with("unix:") {
        return None;
    }
    if argument.bytes().all(|b| b.is_ascii_digit()) {
        return argument.parse().ok();
    }
    argument.rsplit(':').next().and_then(|v| v.parse().ok())
}
pub(super) fn parse_nginx(text: &str) -> Vec<Vhost> {
    let mut hosts = Vec::new();
    let mut depth = 0usize;
    let mut server_depth: Option<usize> = None;
    let mut current = Vhost::default();
    for piece in nginx_pieces(text) {
        match piece {
            Piece::Open(head) => {
                depth += 1;
                if server_depth.is_none() && head == "server" {
                    server_depth = Some(depth);
                    current = Vhost::default();
                }
            }
            Piece::Close => {
                if server_depth == Some(depth) {
                    if !current.names.is_empty() {
                        hosts.push(std::mem::take(&mut current));
                    }
                    server_depth = None;
                }
                depth = depth.saturating_sub(1);
            }
            Piece::Statement(statement) if server_depth == Some(depth) => {
                let mut words = statement.split_whitespace();
                match words.next() {
                    Some("server_name") => current.names.extend(
                        words
                            .filter(|name| !name.starts_with('~') && !name.starts_with('"'))
                            .filter_map(clean_host),
                    ),
                    Some("listen") if current.port.is_none() => {
                        current.port = words.next().and_then(nginx_port);
                    }
                    Some("root") if current.root.is_none() => {
                        let value = words.collect::<Vec<_>>().join(" ");
                        let value = unquote(&value);
                        if !value.is_empty() && value.len() <= 4096 {
                            current.root = Some(value.to_owned());
                        }
                    }
                    _ => {}
                }
            }
            Piece::Statement(_) => {}
        }
    }
    hosts
}

/// Laravel Valet and Herd: linked sites plus parked folders, named `<folder>.<tld>`.
pub(super) fn valet_sites(
    config: &Path,
    warnings: &mut Vec<String>,
) -> Result<Vec<(String, String)>, String> {
    let file = config.join("config.json");
    let settings: serde_json::Value = match read_text(&file, CONFIG_LIMIT) {
        Ok(text) => serde_json::from_str(&text).map_err(|_| {
            format!(
                "{} no contiene una configuración JSON válida.",
                file.display()
            )
        })?,
        Err(message) if file.exists() => return Err(message),
        Err(_) => serde_json::Value::Null,
    };
    let tld = settings["tld"]
        .as_str()
        .filter(|tld| {
            !tld.is_empty() && tld.len() <= 12 && tld.bytes().all(|b| b.is_ascii_alphanumeric())
        })
        .unwrap_or("test")
        .to_ascii_lowercase();
    let mut folders = vec![config.join("Sites")];
    if let Some(paths) = settings["paths"].as_array() {
        folders.extend(
            paths
                .iter()
                .take(16)
                .filter_map(|value| value.as_str())
                .map(PathBuf::from),
        );
    }
    let mut sites = Vec::new();
    for folder in folders {
        let (entries, truncated) = fs::read_dir(&folder)
            .map(|items| limited_entries(items.flatten().map(|item| item.path()), MAX_FILES))
            .unwrap_or_default();
        if truncated {
            warnings.push(format!(
                "{} supera el límite de {MAX_FILES} entradas revisadas.",
                folder.display()
            ));
        }
        for entry in entries {
            let Some(label) = entry.file_name().and_then(|name| name.to_str()) else {
                continue;
            };
            if label.starts_with('.') || !entry.is_dir() {
                continue;
            }
            let Some(name) = clean_host(&format!("{label}.{tld}")) else {
                continue;
            };
            let root = fs::canonicalize(&entry).unwrap_or_else(|_| entry.clone());
            sites.push((name, root.to_string_lossy().into_owned()));
        }
    }
    Ok(sites)
}

fn fresh(domain: String) -> DetectedDomain {
    DetectedDomain {
        domain,
        sources: Vec::new(),
        origin_files: Vec::new(),
        document_root: None,
        port: None,
        address: None,
        managed: false,
        kubo_hosts_line: false,
        importable: false,
        import_name: String::new(),
        note: None,
    }
}
struct Found<'a> {
    name: String,
    source: &'static str,
    file: &'a str,
    root: Option<String>,
    port: Option<u16>,
    address: Option<String>,
    owned: bool,
}
fn record(map: &mut BTreeMap<String, DetectedDomain>, found: Found<'_>) -> bool {
    if map.len() >= MAX_RESULTS && !map.contains_key(&found.name) {
        return false;
    }
    let entry = map
        .entry(found.name.clone())
        .or_insert_with(|| fresh(found.name));
    if !entry.sources.iter().any(|s| s == found.source) {
        entry.sources.push(found.source.to_owned());
    }
    if entry.origin_files.len() < MAX_ORIGINS && !entry.origin_files.iter().any(|f| f == found.file)
    {
        entry.origin_files.push(found.file.to_owned());
    }
    if entry.document_root.is_none() {
        entry.document_root = found.root;
    }
    if entry.port.is_none() {
        entry.port = found.port;
    }
    if entry.address.is_none() {
        entry.address = found.address;
    }
    entry.kubo_hosts_line |= found.owned;
    true
}

pub(super) fn scan(locations: &Locations, managed: &[DomainConfig]) -> DetectionReport {
    let mut map: BTreeMap<String, DetectedDomain> = BTreeMap::new();
    let mut report = DetectionReport::default();
    let mut truncated = false;
    for (source, paths, parse) in [
        (
            APACHE,
            &locations.apache,
            parse_apache as fn(&str) -> Vec<Vhost>,
        ),
        (
            NGINX,
            &locations.nginx,
            parse_nginx as fn(&str) -> Vec<Vhost>,
        ),
    ] {
        let (files, more) = expand(paths);
        if more {
            report.warnings.push(format!(
                "{source}: se alcanzó el límite de {MAX_FILES} archivos revisados."
            ));
        }
        for path in files {
            let file = path.to_string_lossy().into_owned();
            match read_text(&path, CONFIG_LIMIT) {
                Ok(text) => {
                    report.scanned.push(file.clone());
                    for vhost in parse(&text) {
                        for name in &vhost.names {
                            if is_placeholder(name) {
                                continue;
                            }
                            truncated |= !record(
                                &mut map,
                                Found {
                                    name: name.clone(),
                                    source,
                                    file: &file,
                                    root: vhost.root.clone(),
                                    port: vhost.port,
                                    address: None,
                                    owned: false,
                                },
                            );
                        }
                    }
                }
                Err(message) => report.warnings.push(message),
            }
        }
    }
    for config in &locations.valet {
        if !config.is_dir() {
            continue;
        }
        let file = config.to_string_lossy().into_owned();
        report.scanned.push(file.clone());
        let sites = match valet_sites(config, &mut report.warnings) {
            Ok(sites) => sites,
            Err(message) => {
                report.warnings.push(message);
                continue;
            }
        };
        for (name, root) in sites {
            truncated |= !record(
                &mut map,
                Found {
                    name,
                    source: VALET,
                    file: &file,
                    root: Some(root),
                    port: None,
                    address: None,
                    owned: false,
                },
            );
        }
    }
    if let Some(path) = &locations.hosts {
        match read_text(path, HOSTS_LIMIT) {
            Ok(text) => {
                let file = path.to_string_lossy().into_owned();
                report.scanned.push(file.clone());
                for entry in parse_hosts(&text) {
                    truncated |= entry.names.len() > MAX_RESULTS;
                    for name in entry.names.into_iter().take(MAX_RESULTS) {
                        if !dev_like(&name) && !map.contains_key(&name) {
                            continue;
                        }
                        truncated |= !record(
                            &mut map,
                            Found {
                                name,
                                source: HOSTS,
                                file: &file,
                                root: None,
                                port: None,
                                address: Some(entry.address.clone()),
                                owned: entry.owned,
                            },
                        );
                    }
                }
            }
            Err(message) => {
                if path.exists() {
                    report.warnings.push(message);
                }
            }
        }
    }
    let registered: BTreeSet<&str> = managed.iter().map(|c| c.domain.as_str()).collect();
    for domain in map.values_mut() {
        domain.managed = registered.contains(domain.domain.as_str());
        domain.sources.sort_by_key(|source| match source.as_str() {
            HOSTS => 0,
            APACHE => 1,
            NGINX => 2,
            _ => 3,
        });
    }
    // A bare loopback entry only counts when it looks like a development name.
    map.retain(|name, domain| {
        domain.managed || domain.sources.iter().any(|source| source != HOSTS) || dev_like(name)
    });
    for domain in map.values_mut() {
        let valid = validate_domain(&domain.domain).is_ok();
        domain.import_name = if valid {
            domain.domain.clone()
        } else {
            let first = domain.domain.split('.').next().unwrap_or("");
            let suggestion = format!("{first}.localhost");
            validate_domain(&suggestion).unwrap_or_default()
        };
        domain.importable = !domain.managed && !domain.import_name.is_empty();
        domain.note = if domain.managed {
            Some("Ya está gestionado por Kubo.".into())
        } else if !valid && domain.importable {
            Some(format!(
                "Kubo solo admite .test y .localhost; se importaría como {}.",
                domain.import_name
            ))
        } else if !domain.importable {
            Some("El nombre no se puede convertir a un dominio admitido por Kubo.".into())
        } else {
            None
        };
    }
    report.domains = map.into_values().collect();
    if truncated {
        report
            .warnings
            .push(format!("Se alcanzó el límite de {MAX_RESULTS} dominios; revisa también las configuraciones de origen."));
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;

    const APACHE_CONF: &str = r#"
# comentario
<VirtualHost *:8080>
    ServerName tienda.test:8080
    ServerAlias www.tienda.test "otra.test" *.wild.test
    DocumentRoot "/Users/dev/tienda/public"
</VirtualHost>
<VirtualHost 127.0.0.1:80>
    ServerName dummy-host.example.com
    DocumentRoot "/docs/dummy"
</VirtualHost>
<virtualhost _default_:443>
    DocumentRoot /sin/nombre
</virtualhost>
"#;
    const NGINX_CONF: &str = r#"
http {
    server {
        listen 127.0.0.1:8081 ssl;
        server_name api.test ~^regex$ _ "";
        root /srv/api/public; # comentario
        location / { try_files $uri /index.php; }
    }
    server {
        listen [::]:80;
        server_name blog.localhost; root "/srv/blog";
    }
}
"#;

    #[test]
    fn hosts_keep_only_loopback_names_and_flag_kubo_lines() {
        let entries: Vec<_> = parse_hosts(
            "127.0.0.1 localhost\n::1 localhost ip6-localhost\n127.0.0.1 App.TEST www.app.test # nota\n\
             0.0.0.0 ads.example\n192.168.1.5 nas.local\n127.0.0.1 kubernetes.docker.internal\n\
             127.0.0.1 mi.test # kubo-domain:mi.test\n# 127.0.0.1 comentado.test\n",
        ).collect();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].names, ["app.test", "www.app.test"]);
        assert!(!entries[0].owned);
        assert_eq!(entries[1].names, ["mi.test"]);
        assert!(entries[1].owned);
    }
    #[test]
    fn apache_vhosts_provide_names_root_and_port() {
        let hosts = parse_apache(APACHE_CONF);
        assert_eq!(hosts.len(), 2);
        assert_eq!(
            hosts[0].names,
            ["tienda.test", "www.tienda.test", "otra.test"]
        );
        assert_eq!(hosts[0].root.as_deref(), Some("/Users/dev/tienda/public"));
        assert_eq!(hosts[0].port, Some(8080));
        assert_eq!(hosts[1].names, ["dummy-host.example.com"]);
    }
    #[test]
    fn nginx_servers_ignore_nested_blocks_and_regex_names() {
        let hosts = parse_nginx(NGINX_CONF);
        assert_eq!(hosts.len(), 2);
        assert_eq!(hosts[0].names, ["api.test"]);
        assert_eq!(hosts[0].port, Some(8081));
        assert_eq!(hosts[0].root.as_deref(), Some("/srv/api/public"));
        assert_eq!(hosts[1].names, ["blog.localhost"]);
        assert_eq!(hosts[1].port, Some(80));
        assert_eq!(hosts[1].root.as_deref(), Some("/srv/blog"));
    }
    #[test]
    fn scan_merges_sources_marks_managed_and_suggests_names() {
        let temp = tempfile::tempdir().unwrap();
        let hosts = temp.path().join("hosts");
        fs::write(
            &hosts,
            "127.0.0.1 tienda.test\n127.0.0.1 gestionado.test # kubo-domain:gestionado.test\n\
             127.0.0.1 anuncios.com\n127.0.0.1 mi-sitio.local\n",
        )
        .unwrap();
        let apache = temp.path().join("vhosts.conf");
        fs::write(&apache, APACHE_CONF).unwrap();
        let nginx = temp.path().join("nginx");
        fs::create_dir_all(&nginx).unwrap();
        fs::write(nginx.join("api.conf"), NGINX_CONF).unwrap();
        let valet = temp.path().join("valet");
        let site = temp.path().join("proyectos/laravel-app");
        fs::create_dir_all(valet.join("Sites")).unwrap();
        fs::create_dir_all(&site).unwrap();
        fs::write(valet.join("config.json"), r#"{"tld":"test"}"#).unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(&site, valet.join("Sites/laravel-app")).unwrap();
        let managed = DomainConfig {
            domain: "gestionado.test".into(),
            project_path: "/p".into(),
            document_root: "/p/public".into(),
            port: 8088,
            provider_id: "x".into(),
            target: super::super::DomainTarget::Php,
        };
        let report = scan(
            &Locations {
                hosts: Some(hosts),
                apache: vec![apache],
                nginx: vec![nginx],
                valet: vec![valet],
            },
            &[managed],
        );
        let find = |name: &str| report.domains.iter().find(|d| d.domain == name);
        let shop = find("tienda.test").unwrap();
        assert_eq!(shop.sources, ["hosts", "apache"]);
        assert_eq!(shop.port, Some(8080));
        assert_eq!(
            shop.document_root.as_deref(),
            Some("/Users/dev/tienda/public")
        );
        assert!(shop.importable && shop.note.is_none());
        let owned = find("gestionado.test").unwrap();
        assert!(owned.managed && owned.kubo_hosts_line && !owned.importable);
        assert!(find("anuncios.com").is_none());
        assert!(find("dummy-host.example.com").is_none());
        let local = find("mi-sitio.local").unwrap();
        assert_eq!(local.import_name, "mi-sitio.localhost");
        assert!(local.importable && local.note.is_some());
        assert_eq!(find("api.test").unwrap().sources, ["nginx"]);
        #[cfg(unix)]
        {
            let laravel = find("laravel-app.test").unwrap();
            assert_eq!(laravel.sources, ["valet"]);
            assert!(laravel
                .document_root
                .as_deref()
                .unwrap()
                .ends_with("laravel-app"));
        }
    }
    #[test]
    fn hosts_noise_does_not_exhaust_the_budget_for_real_sites() {
        let temp = tempfile::tempdir().unwrap();
        let hosts = temp.path().join("hosts");
        let apache = temp.path().join("vhosts.conf");
        let mut text: String = (0..MAX_RESULTS * 2)
            .map(|index| format!("127.0.0.1 tracker-{index}.com\n"))
            .collect();
        text.push_str("127.0.0.1 real.test company.com\n");
        fs::write(&hosts, text).unwrap();
        fs::write(
            &apache,
            "<VirtualHost *:8080>\nServerName company.com\nDocumentRoot /fixture\n</VirtualHost>",
        )
        .unwrap();
        let report = scan(
            &Locations {
                hosts: Some(hosts),
                apache: vec![apache],
                ..Locations::default()
            },
            &[],
        );
        assert_eq!(report.domains.len(), 2);
        assert!(report.warnings.is_empty());
        let company = report
            .domains
            .iter()
            .find(|d| d.domain == "company.com")
            .unwrap();
        assert_eq!(company.sources, [HOSTS, APACHE]);
        assert_eq!(company.address.as_deref(), Some("127.0.0.1"));
    }

    #[test]
    fn directory_enumeration_consumes_only_the_budget_plus_one() {
        let consumed = std::cell::Cell::new(0);
        let entries = (0..MAX_FILES * 10).map(|index| {
            consumed.set(consumed.get() + 1);
            PathBuf::from(index.to_string())
        });
        let (files, truncated) = limited_entries(entries, MAX_FILES);
        assert_eq!(files.len(), MAX_FILES);
        assert!(truncated);
        assert_eq!(consumed.get(), MAX_FILES + 1);
    }

    #[test]
    fn record_never_retains_more_than_the_domain_budget() {
        let mut map = BTreeMap::new();
        for index in 0..MAX_RESULTS + 100 {
            record(
                &mut map,
                Found {
                    name: format!("site-{index}.test"),
                    source: APACHE,
                    file: "fixture.conf",
                    root: None,
                    port: None,
                    address: None,
                    owned: false,
                },
            );
            assert!(map.len() <= MAX_RESULTS);
        }
        record(
            &mut map,
            Found {
                name: "site-0.test".into(),
                source: NGINX,
                file: "other.conf",
                root: Some("/fixture".into()),
                port: None,
                address: None,
                owned: false,
            },
        );
        assert_eq!(map["site-0.test"].sources.len(), 2);
    }

    #[test]
    fn config_directory_budget_is_reported() {
        let temp = tempfile::tempdir().unwrap();
        for index in 0..MAX_FILES + 1 {
            fs::write(temp.path().join(format!("{index}.conf")), "# fixture").unwrap();
        }
        let report = scan(
            &Locations {
                apache: vec![temp.path().into()],
                ..Locations::default()
            },
            &[],
        );
        assert_eq!(report.scanned.len(), MAX_FILES);
        assert!(report
            .warnings
            .iter()
            .any(|warning| warning.contains("límite")));
    }

    #[test]
    fn oversized_valet_config_is_reported_without_scanning_its_sites() {
        let temp = tempfile::tempdir().unwrap();
        let config = temp.path().join("valet");
        fs::create_dir_all(config.join("Sites/app")).unwrap();
        fs::write(
            config.join("config.json"),
            vec![b' '; (CONFIG_LIMIT + 1) as usize],
        )
        .unwrap();
        let report = scan(
            &Locations {
                valet: vec![config],
                ..Locations::default()
            },
            &[],
        );
        assert!(report.domains.is_empty());
        assert_eq!(report.warnings.len(), 1);
        assert!(report.warnings[0].contains("límite"));
    }

    #[test]
    fn missing_and_oversized_files_are_reported_without_failing() {
        let temp = tempfile::tempdir().unwrap();
        let big = temp.path().join("big.conf");
        fs::write(&big, vec![b'#'; (CONFIG_LIMIT + 1) as usize]).unwrap();
        let report = scan(
            &Locations {
                hosts: Some(temp.path().join("no-existe")),
                apache: vec![big, temp.path().join("tampoco")],
                ..Locations::default()
            },
            &[],
        );
        assert!(report.domains.is_empty());
        assert_eq!(report.warnings.len(), 1);
    }
}
