use super::*;
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Web,
    Mysql,
    Postgres,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Package {
    pub id: String,
    pub role: Role,
    pub version: String,
    pub platform: String,
    pub arch: String,
    pub url: String,
    pub size: u64,
    pub sha256: String,
    pub strip_prefix: String,
    pub license: String,
    pub source: String,
    pub max_expanded: u64,
    #[serde(default)]
    pub bundled: bool,
}
pub fn packages() -> Vec<Package> {
    serde_json::from_str(include_str!(concat!(
        env!("OUT_DIR"),
        "/kubo-component-catalog.json"
    )))
    .unwrap_or_default()
}
pub fn find(id: &str) -> Result<Package, String> {
    packages()
        .into_iter()
        .find(|p| {
            p.id == id && p.platform == std::env::consts::OS && p.arch == std::env::consts::ARCH
        })
        .ok_or_else(|| "No existe un paquete verificado para esta plataforma/arquitectura.".into())
}
