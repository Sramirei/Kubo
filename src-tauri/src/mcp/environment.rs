//! Adaptador de `Environment` sobre el registro, los entornos y los dominios de Kubo.
use super::operations::{Check, DomainStep, Environment, Observed, Prepared, RuntimeStep, Site};
use super::*;
use crate::{
    domains::{self, DomainInput, DomainManager, DomainTarget},
    project_runtime::{self as runtime, Plan as Recipe, ProxyEndpoint, RuntimeInput},
    projects::{self, Project},
};
use serde_json::{json, Value};
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard},
};

/// Mensajes fijos: un error del sistema puede contener rutas o texto del proyecto.
const UNPLANNABLE: &str =
    "No se pudo preparar el plan. Revisa en Kubo el script, el puerto, la carpeta y los proveedores.";
const OTHER_RECIPE: &str =
    "El proyecto ya está en marcha con otra receta o en un estado sin confirmar. Revísalo en Kubo.";
const TAKEN: &str = "Ya hay un dominio con ese nombre o puerto y otra configuración en Kubo.";

fn unplannable<E>(_: E) -> String {
    UNPLANNABLE.into()
}

pub struct NativeEnvironment {
    pub registry: PathBuf,
    pub runtimes: Arc<runtime::Manager>,
    /// El mismo cerrojo que usan las órdenes de la interfaz.
    pub gate: Arc<Mutex<()>>,
    pub domains: Arc<DomainManager>,
}

impl NativeEnvironment {
    fn lock(&self) -> Result<MutexGuard<'_, ()>, String> {
        self.gate
            .lock()
            .map_err(|_| "El entorno no está disponible.".into())
    }
    fn project(&self, id: &str) -> Result<Project, String> {
        project(&self.registry, id)
    }
    fn static_folder(root: &Path, folder: Option<StaticFolder>) -> Result<PathBuf, String> {
        let chosen = match folder {
            Some(StaticFolder::Root) => root.to_path_buf(),
            Some(StaticFolder::Dist) => root.join("dist"),
            Some(StaticFolder::Build) => root.join("build"),
            None => ["dist", "build"]
                .map(|name| root.join(name))
                .into_iter()
                .find(|path| path.join("index.html").is_file())
                .unwrap_or_else(|| root.to_path_buf()),
        };
        let chosen = chosen.canonicalize().map_err(unplannable)?;
        // Un enlace dentro del proyecto no puede publicar una carpeta de fuera.
        if !chosen.starts_with(root) {
            return Err(UNPLANNABLE.into());
        }
        Ok(chosen)
    }
    fn site(&self, project: &Project, request: &DomainRequest) -> Result<DomainStep, String> {
        let root = Path::new(&project.path)
            .canonicalize()
            .map_err(unplannable)?;
        let (target, folder) = match request.kind {
            SiteType::Php => (DomainTarget::Php, root.clone()),
            SiteType::Static => (
                DomainTarget::Static { spa: request.spa },
                Self::static_folder(&root, request.folder)?,
            ),
            SiteType::Proxy => (
                DomainTarget::Proxy {
                    project_id: project.id.clone(),
                },
                root.clone(),
            ),
        };
        let provider = self
            .domains
            .provider_list()
            .into_iter()
            .find(|p| {
                if target.is_php() {
                    p.available
                } else {
                    Path::new(&p.apache_path).is_file()
                }
            })
            .ok_or_else(|| UNPLANNABLE.to_owned())?;
        let mut input = DomainInput {
            domain: request.name.clone(),
            project_path: folder.to_str().ok_or(UNPLANNABLE)?.into(),
            port: request.port,
            provider_id: provider.id,
            target,
        };
        let (folder, root) = domains::reviewed_folders(&input).map_err(unplannable)?;
        if folder != input.project_path {
            return Err(UNPLANNABLE.into());
        }
        let mut creates = true;
        for existing in self.domains.list().map_err(unplannable)? {
            let c = existing.config;
            if c.domain != input.domain && c.port != input.port {
                continue;
            }
            // Un dominio ya registrado conserva su proveedor.
            input.provider_id = c.provider_id.clone();
            if c.domain != input.domain
                || c.port != input.port
                || c.project_path != input.project_path
                || c.target != input.target
            {
                return Err(TAKEN.into());
            }
            creates = false;
        }
        let site = self
            .domains
            .reviewed_site(&input.domain)
            .map_err(unplannable)?;
        if site.is_none() != creates {
            return Err(TAKEN.into());
        }
        let (generation, running) = if let Some((s, g)) = site {
            let c = s.config;
            if c.document_root != root
                || c.project_path != input.project_path
                || c.target != input.target
                || c.provider_id != input.provider_id
                || c.port != input.port
            {
                return Err(TAKEN.into());
            }
            (Some(g), s.state != "stopped")
        } else {
            (None, false)
        };
        Ok(DomainStep {
            input,
            creates,
            root,
            generation,
            running,
        })
    }
}

pub fn project(registry: &Path, id: &str) -> Result<Project, String> {
    projects::list(registry)?
        .into_iter()
        .find(|view| view.project.id == id)
        .map(|view| view.project)
        .ok_or_else(|| "El proyecto ya no está registrado.".into())
}
/// Cambiar la carpeta registrada invalida la concesión.
pub fn identity(project: &Project) -> Result<String, String> {
    let folder = Path::new(&project.path)
        .canonicalize()
        .map_err(|_| "La carpeta del proyecto no está disponible.")?;
    Ok(format!("{}:{}", project.id, folder.display()))
}

impl Environment for NativeEnvironment {
    fn identity(&self, project_id: &str) -> Result<String, String> {
        identity(&self.project(project_id)?)
    }
    fn inspect(&self, project_id: &str) -> Result<Value, String> {
        let _guard = self.lock()?;
        let project = self.project(project_id)?;
        let inspection = self.runtimes.inspect(&project).map_err(unplannable)?;
        let status = self.runtimes.status(project_id).map_err(unplannable)?;
        Ok(json!({
            "scripts": inspection.scripts.iter().take(50)
                .map(|s| json!({"name":s.name,"supported":s.supported})).collect::<Vec<_>>(),
            "providers": inspection.providers.iter()
                .map(|p| json!({"id":p.id,"nodeVersion":p.node_version,"npmVersion":p.npm_version}))
                .collect::<Vec<_>>(),
            "reason": inspection.reason,
            "runtime": {"state":status.state,"url":status.url.filter(|_| status.state == "ready")},
            "siteTypes": ["php","static","proxy"],
        }))
    }
    fn prepare(&self, project_id: &str, request: &EnvironmentRequest) -> Result<Prepared, String> {
        let _guard = self.lock()?;
        let project = self.project(project_id)?;
        let domain = request
            .domain
            .as_ref()
            .map(|d| self.site(&project, d))
            .transpose()?;
        let Some(wanted) = &request.runtime else {
            return Ok(Prepared {
                runtime: None,
                domain,
            });
        };
        let provider_id = match &wanted.provider_id {
            Some(id) => id.clone(),
            None => self
                .runtimes
                .inspect(&project)
                .map_err(unplannable)?
                .providers
                .first()
                .map(|p| p.id.clone())
                .ok_or_else(|| UNPLANNABLE.to_owned())?,
        };
        let recipe = self
            .runtimes
            .preview(
                &project,
                RuntimeInput {
                    script: wanted.script.clone(),
                    provider_id,
                    port: wanted.port,
                    proxy: request.domain.as_ref().map(|d| ProxyEndpoint {
                        domain: d.name.clone(),
                        port: d.port,
                    }),
                },
            )
            .map_err(unplannable)?;
        let status = self.runtimes.status(project_id).map_err(unplannable)?;
        let starts = match status.state.as_str() {
            "stopped" | "error" => true,
            "ready" if status.recipe.as_ref() == Some(&recipe) => false,
            _ => return Err(OTHER_RECIPE.into()),
        };
        Ok(Prepared {
            runtime: Some(RuntimeStep {
                recipe,
                starts,
                generation: self.runtimes.generation(project_id).map_err(unplannable)?,
            }),
            domain,
        })
    }
    fn runtime(&self, project_id: &str) -> Result<Observed, String> {
        let status = self.runtimes.status(project_id)?;
        Ok(Observed {
            generation: self.runtimes.generation(project_id)?,
            revision: status.recipe.map(|r| r.revision),
            url: status.url,
            state: status.state,
        })
    }
    fn verify_recipe(&self, recipe: &Recipe, generation: &str) -> Result<(), String> {
        let id = &recipe.project_id;
        let current = self
            .runtimes
            .preview(&self.project(id)?, recipe.input.clone())?;
        if &current != recipe
            || self.runtimes.status(id)?.state != "ready"
            || self.runtimes.generation(id)?.as_deref() != Some(generation)
        {
            return Err(OTHER_RECIPE.into());
        }
        Ok(())
    }
    fn start_runtime(
        &self,
        id: &str,
        recipe: &Recipe,
        check: &Check<'_>,
    ) -> Result<String, String> {
        let _guard = self.lock()?;
        let project = self.project(id)?;
        if self.runtimes.generation(id)?.is_some() {
            return Err(OTHER_RECIPE.into());
        }
        check()?;
        self.runtimes
            .start(&project, recipe.input.clone(), &recipe.revision)?;
        self.runtimes
            .generation(id)?
            .ok_or_else(|| OTHER_RECIPE.into())
    }
    fn stop_runtime(&self, id: &str, generation: &str, check: &Check<'_>) -> Result<(), String> {
        let _guard = self.lock()?;
        if self.runtimes.generation(id)?.as_deref() != Some(generation) {
            return Err(OTHER_RECIPE.into());
        }
        check()?;
        let status = self.runtimes.stop(id)?;
        if status.state == "uncertain" {
            return Err("No se confirmó el cierre del proyecto.".into());
        }
        Ok(())
    }
    fn domain(&self, name: &str) -> Result<Option<Site>, String> {
        Ok(self
            .domains
            .reviewed_site(name)?
            .map(|(d, generation)| Site {
                generation,
                running: d.state != "stopped",
                url: d.url,
                input: DomainInput {
                    domain: d.config.domain,
                    project_path: d.config.project_path,
                    port: d.config.port,
                    provider_id: d.config.provider_id,
                    target: d.config.target,
                },
            }))
    }
    fn create_domain(&self, step: &DomainStep, check: &Check<'_>) -> Result<u64, String> {
        let _guard = self.lock()?;
        self.domains
            .create_checked(step.input.clone(), |c| {
                if c.project_path != step.input.project_path || c.document_root != step.root {
                    return Err(TAKEN.into());
                }
                check()
            })
            .map(|(_, g)| g)
    }
    fn start_domain(&self, name: &str, generation: u64, check: &Check<'_>) -> Result<u64, String> {
        let _guard = self.lock()?;
        let (status, g) = self.domains.start_checked(name, |current, running| {
            if current != generation || running {
                return Err(TAKEN.into());
            }
            check()
        })?;
        if matches!(status.state.as_str(), "error" | "stopped") {
            return Err(status
                .error
                .unwrap_or_else(|| "El dominio no se inició.".into()));
        }
        Ok(g)
    }
    fn stop_domain(&self, name: &str, generation: u64, check: &Check<'_>) -> Result<(), String> {
        let _guard = self.lock()?;
        self.domains
            .stop_checked(name, |current, running| {
                if current != generation || !running {
                    return Err(TAKEN.into());
                }
                check()
            })
            .map(|_| ())
    }
    fn remove_domain(&self, name: &str, generation: u64, check: &Check<'_>) -> Result<(), String> {
        let _guard = self.lock()?;
        self.domains.remove_checked(name, |current, running| {
            if current != generation || running {
                return Err(TAKEN.into());
            }
            check()
        })
    }
}
