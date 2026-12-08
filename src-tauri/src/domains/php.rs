//! Per-domain PHP limits: the `php.ini` values most often changed, as typed settings.
//! Kubo never edits the vendor's `php.ini`; values live in the domain's own folder.
use serde::{Deserialize, Serialize};

pub(super) const FILE: &str = "php-settings.json";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PhpSettings {
    pub memory_limit_mb: u32,
    pub upload_max_mb: u32,
    pub max_execution_seconds: u32,
    pub display_errors: bool,
    pub timezone: String,
}

impl Default for PhpSettings {
    fn default() -> Self {
        Self {
            memory_limit_mb: 128,
            upload_max_mb: 2,
            max_execution_seconds: 30,
            display_errors: false,
            timezone: String::new(),
        }
    }
}

impl PhpSettings {
    pub(super) fn validate(&self) -> Result<(), String> {
        if !(16..=4096).contains(&self.memory_limit_mb)
            || !(1..=2048).contains(&self.upload_max_mb)
            || !(1..=3600).contains(&self.max_execution_seconds)
        {
            return Err(
                "Usa memoria de 16 a 4096 MB, subida de 1 a 2048 MB y ejecución de 1 a 3600 segundos."
                    .into(),
            );
        }
        if self.timezone.len() > 64
            || !self
                .timezone
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"/_+-".contains(&byte))
        {
            return Err("Usa una zona horaria como America/Bogota o déjala vacía.".into());
        }
        Ok(())
    }

    fn values(&self) -> Vec<(&'static str, String)> {
        let mut values = vec![
            ("memory_limit", format!("{}M", self.memory_limit_mb)),
            ("upload_max_filesize", format!("{}M", self.upload_max_mb)),
            // The request body carries the file plus the rest of the form.
            ("post_max_size", format!("{}M", self.upload_max_mb + 8)),
            ("max_execution_time", self.max_execution_seconds.to_string()),
        ];
        if !self.timezone.is_empty() {
            values.push(("date.timezone", self.timezone.clone()));
        }
        values
    }

    /// Directives for mod_php inside the owned VirtualHost.
    pub(super) fn apache(&self) -> String {
        let mut lines: String = self
            .values()
            .iter()
            .map(|(name, value)| format!("\n  php_admin_value {name} \"{value}\""))
            .collect();
        lines.push_str(&format!(
            "\n  php_admin_flag display_errors {}",
            if self.display_errors { "On" } else { "Off" }
        ));
        lines
    }

    /// Directives for the owned PHP-FPM pool.
    #[cfg(unix)]
    pub(super) fn fpm(&self) -> String {
        let mut lines: String = self
            .values()
            .iter()
            .map(|(name, value)| format!("php_admin_value[{name}] = {value}\n"))
            .collect();
        lines.push_str(&format!(
            "php_admin_flag[display_errors] = {}\n",
            if self.display_errors { "on" } else { "off" }
        ));
        lines
    }
}
