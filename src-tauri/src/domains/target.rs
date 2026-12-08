//! Tipos de dominio. PHP es el predeterminado y conserva el registro anterior (ADR 0018).
use super::*;

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum DomainTarget {
    #[default]
    Php,
    Static {
        spa: bool,
    },
    Proxy {
        project_id: String,
    },
}
impl DomainTarget {
    pub fn is_php(&self) -> bool {
        *self == Self::Php
    }
    pub(super) fn running_state(&self) -> &'static str {
        if self.is_php() {
            "php_ready"
        } else {
            "ready"
        }
    }
}

/// Destino verificado de un proyecto propio. Nunca llega desde la interfaz.
pub struct ProxyBinding {
    pub port: u16,
    pub health_path: String,
    pub secret: String,
}
pub trait ProxyRuntimes: Send + Sync {
    /// Registra el dominio como consumidor si la receta activa lo autoriza.
    fn acquire(
        &self,
        project_id: &str,
        domain: &str,
        external_port: u16,
    ) -> Result<ProxyBinding, String>;
    /// La misma instancia que se entregó sigue siendo propia y no se está deteniendo.
    fn alive(&self, project_id: &str, secret: &str) -> bool;
    fn release(&self, project_id: &str, domain: &str);
}
pub(super) struct Lease {
    pub runtimes: Arc<dyn ProxyRuntimes>,
    pub project_id: String,
    pub domain: String,
    pub secret: String,
}
impl Lease {
    pub fn alive(&self) -> bool {
        self.runtimes.alive(&self.project_id, &self.secret)
    }
}
impl Drop for Lease {
    fn drop(&mut self) {
        self.runtimes.release(&self.project_id, &self.domain);
    }
}

/// Carpeta compilada elegida: no se deduce `public/` ni se publica el código fuente.
pub(super) fn static_root(path: &str) -> Result<(String, String), String> {
    let root =
        fs::canonicalize(path).map_err(|_| "La carpeta compilada no existe o no se puede leer.")?;
    if !root.is_dir() || root.parent().is_none() {
        return Err("Selecciona la carpeta compilada; no la raíz del sistema.".into());
    }
    if root.join("package.json").exists() {
        return Err("Elige la carpeta compilada (por ejemplo dist/), no el proyecto.".into());
    }
    if !fs::symlink_metadata(root.join("index.html")).is_ok_and(|m| m.is_file()) {
        return Err("La carpeta compilada necesita un index.html.".into());
    }
    let root = safe_path(&root)?;
    Ok((root.clone(), root))
}

/// El proxy no sirve archivos: la carpeta del proyecto se guarda solo como referencia.
fn proxy_folder(path: &str) -> Result<(String, String), String> {
    let folder =
        fs::canonicalize(path).map_err(|_| "La carpeta del proyecto no está disponible.")?;
    if !folder.is_dir() || folder.parent().is_none() {
        return Err("Selecciona una carpeta de proyecto.".into());
    }
    let folder = safe_path(&folder)?;
    Ok((folder.clone(), folder))
}

pub(super) fn folders(target: &DomainTarget, path: &str) -> Result<(String, String), String> {
    match target {
        DomainTarget::Php => document_root(path),
        DomainTarget::Static { .. } => static_root(path),
        DomainTarget::Proxy { project_id } => {
            if project_id.is_empty() || project_id.len() > 256 {
                return Err("Identificador de proyecto inválido.".into());
            }
            proxy_folder(path)
        }
    }
}

fn load_module(
    config: &mut String,
    p: &Provider,
    compiled: &str,
    module: &str,
    required: bool,
) -> Result<(), String> {
    if compiled.lines().any(|line| {
        let line = line.trim();
        line == format!("mod_{module}.c") || (module == "mpm_prefork" && line == "prefork.c")
    }) {
        return Ok(());
    }
    let file = p.modules.join(format!("mod_{module}.so"));
    if file.is_file() {
        config.push_str(&format!(
            "LoadModule {module}_module \"{}\"\n",
            safe_path(&file)?
        ));
    } else if required {
        return Err(format!(
            "El Apache elegido no incluye {module}. Selecciona otro proveedor."
        ));
    }
    Ok(())
}

/// Configuración Apache sin PHP, para estáticos y para el proxy de un proyecto propio.
pub(super) fn web_config(
    c: &DomainConfig,
    p: &Provider,
    folder: &Path,
    health: &Path,
    compiled: &str,
    upstream: Option<u16>,
) -> Result<String, String> {
    let own = safe_path(folder)?;
    let mut config = format!("# Kubo: archivo propio, no incluye la configuración del proveedor.\nServerRoot \"{own}\"\nDefaultRuntimeDir \"{own}\"\nPidFile \"{own}/httpd.pid\"\nListen 127.0.0.1:{}\nServerName {}\n", c.port, c.domain);
    for module in [
        "mpm_prefork",
        "unixd",
        "authz_core",
        "authz_host",
        "dir",
        "mime",
        "rewrite",
        "alias",
    ] {
        load_module(&mut config, p, compiled, module, true)?;
    }
    if upstream.is_some() {
        for module in ["proxy", "proxy_http"] {
            load_module(&mut config, p, compiled, module, true)?;
        }
        config.push_str("ProxyRequests Off\n");
    }
    // Cada WebSocket o SSE abierto ocupa un worker prefork durante toda la conexión.
    let (workers, timeout) = if upstream.is_some() {
        (32, 300)
    } else {
        (8, 20)
    };
    config.push_str(&format!("ErrorLog /dev/stderr\nLogLevel warn\nServerTokens Prod\nServerSignature Off\nTraceEnable Off\nTimeout {timeout}\nKeepAlive Off\nStartServers 2\nMinSpareServers 1\nMaxSpareServers 4\nMaxRequestWorkers {workers}\nTypesConfig /dev/null\n{MIME_TYPES}<Directory />\n  AllowOverride None\n  Require all denied\n</Directory>\n"));
    config.push_str(&format!(
        "<VirtualHost 127.0.0.1:{port}>\n  ServerName {domain}\n  RewriteEngine On\n  RewriteCond %{{HTTP_HOST}} !^{escaped}(:{port})?$ [NC]\n  RewriteRule ^ - [R=421,L]\n",
        port = c.port,
        domain = c.domain,
        escaped = c.domain.replace('.', "\\.")
    ));
    if let Some(upstream) = upstream {
        config.push_str(&format!("  ProxyPreserveHost On\n  <Proxy \"http://127.0.0.1:{upstream}/\">\n    Require local\n  </Proxy>\n  ProxyPass \"/\" \"http://127.0.0.1:{upstream}/\" upgrade=websocket flushpackets=on retry=0\n"));
    } else {
        let fallback = if c.target == (DomainTarget::Static { spa: true }) {
            "FallbackResource /index.html"
        } else {
            ""
        };
        config.push_str(&format!(
            r#"  DocumentRoot "{root}"
  DirectoryIndex index.html
  <Directory "{root}">
    Options None
    AllowOverride None
    Require local
    {fallback}
  </Directory>
  <FilesMatch "(?i)\.(php[0-9]*|phtml|phar)$">
    Require all denied
  </FilesMatch>
  <FilesMatch "{PRIVATE_FILES}">
    Require all denied
  </FilesMatch>
  <DirectoryMatch "(?i)/(vendor|node_modules|\.git)(/|$)">
    Require all denied
  </DirectoryMatch>
  Alias /__kubo_health/ "{health}/"
  <Directory "{health}">
    AllowOverride None
    Options None
    Require local
  </Directory>
"#,
            root = c.document_root,
            health = safe_path(health)?,
        ));
    }
    config.push_str("</VirtualHost>\n");
    Ok(config)
}

/// La respuesta debe venir de la instancia propia a través del proxy.
pub(super) fn proxy_health(c: &DomainConfig, binding: &ProxyBinding) -> bool {
    let Some(response) = fetch(c, &binding.health_path) else {
        return false;
    };
    let Some((headers, _)) = response.split_once("\r\n\r\n") else {
        return false;
    };
    headers.split(' ').nth(1) == Some("204")
        && headers.lines().any(|line| {
            line.split_once(':').is_some_and(|(name, value)| {
                name.eq_ignore_ascii_case("x-kubo-instance") && value.trim() == binding.secret
            })
        })
}
