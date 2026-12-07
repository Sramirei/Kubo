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
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
        .map(PathBuf::from);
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
fn expand(paths: &[PathBuf]) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for path in paths {
        if path.is_dir() {
            let mut inside: Vec<PathBuf> = fs::read_dir(path)
                .map(|entries| entries.flatten().map(|entry| entry.path()).collect())
                .unwrap_or_default();
            inside.sort();
            files.extend(inside.into_iter().filter(|file| file.is_file()));
        } else if path.is_file() {
            files.push(path.clone());
        }
        if files.len() >= MAX_FILES {
            files.truncate(MAX_FILES);
            break;
        }
    }
    files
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

pub(super) fn parse_hosts(text: &str) -> Vec<HostEntry> {
    let mut entries = Vec::new();
    for line in text.lines() {
        let owned = line.contains("# kubo-domain:");
        let body = line.split('#').next().unwrap_or("");
        let mut fields = body.split_whitespace();
        let Some(address) = fields.next() else {
            continue;
        };
        match address.parse::<IpAddr>() {
            Ok(ip) if ip.is_loopback() => {}
            _ => continue,
        }
        let names: Vec<String> = fields.filter_map(clean_host).collect();
        if !names.is_empty() {
            entries.push(HostEntry {
                address: address.to_owned(),
                names,
                owned,
            });
        }
    }
    entries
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
                if !value.is_empty() {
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
                        if !value.is_empty() {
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
pub(super) fn valet_sites(config: &Path) -> Vec<(String, String)> {
    let settings: serde_json::Value = fs::read(config.join("config.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or(serde_json::Value::Null);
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
        let mut entries: Vec<PathBuf> = fs::read_dir(&folder)
            .map(|items| items.flatten().map(|item| item.path()).collect())
            .unwrap_or_default();
        entries.sort();
        for entry in entries.into_iter().take(MAX_FILES) {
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
    sites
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
fn record(map: &mut BTreeMap<String, DetectedDomain>, found: Found<'_>) {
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
}

pub(super) fn scan(locations: &Locations, managed: &[DomainConfig]) -> DetectionReport {
    let mut map: BTreeMap<String, DetectedDomain> = BTreeMap::new();
    let mut report = DetectionReport::default();
    if let Some(path) = &locations.hosts {
        match read_text(path, HOSTS_LIMIT) {
            Ok(text) => {
                let file = path.to_string_lossy().into_owned();
                report.scanned.push(file.clone());
                for entry in parse_hosts(&text) {
                    for name in entry.names {
                        record(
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
    for (source, paths, parse) in [
        (APACHE, &locations.apache, parse_apache as fn(&str) -> Vec<Vhost>),
        (NGINX, &locations.nginx, parse_nginx as fn(&str) -> Vec<Vhost>),
    ] {
        for path in expand(paths) {
            let file = path.to_string_lossy().into_owned();
            match read_text(&path, CONFIG_LIMIT) {
                Ok(text) => {
                    report.scanned.push(file.clone());
                    for vhost in parse(&text) {
                        for name in &vhost.names {
                            if is_placeholder(name) {
                                continue;
                            }
                            record(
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
        for (name, root) in valet_sites(config) {
            record(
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
    let registered: BTreeSet<&str> = managed.iter().map(|c| c.domain.as_str()).collect();
    for domain in map.values_mut() {
        domain.managed = registered.contains(domain.domain.as_str());
    }
    // A bare loopback entry only counts when it looks like a development name.
    map.retain(|name, domain| {
        domain.managed
            || domain.sources.iter().any(|source| source != HOSTS)
            || dev_like(name)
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
    if report.domains.len() > MAX_RESULTS {
        report.domains.truncate(MAX_RESULTS);
        report
            .warnings
            .push(format!("Se muestran los primeros {MAX_RESULTS} dominios."));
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
        let entries = parse_hosts(
            "127.0.0.1 localhost\n::1 localhost ip6-localhost\n127.0.0.1 App.TEST www.app.test # nota\n\
             0.0.0.0 ads.example\n192.168.1.5 nas.local\n127.0.0.1 kubernetes.docker.internal\n\
             127.0.0.1 mi.test # kubo-domain:mi.test\n# 127.0.0.1 comentado.test\n",
        );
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
        assert_eq!(shop.document_root.as_deref(), Some("/Users/dev/tienda/public"));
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
            assert!(laravel.document_root.as_deref().unwrap().ends_with("laravel-app"));
        }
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
