//! Concesiones que permiten a un dominio propio usar una instancia en marcha.
use super::*;
use crate::domains::{ProxyBinding, ProxyRuntimes};

impl ProxyRuntimes for Manager {
    fn acquire(
        &self,
        project_id: &str,
        domain: &str,
        external_port: u16,
    ) -> Result<ProxyBinding, String> {
        let entry = self.entry(project_id)?;
        let mut e = entry.lock().map_err(err)?;
        if self.closing.load(Ordering::Acquire) || e.refresh()?.state != "ready" {
            return Err("Inicia primero el proyecto y espera a que esté disponible.".into());
        }
        let input = &e
            .status
            .recipe
            .as_ref()
            .ok_or("Falta la receta activa.")?
            .input;
        if !input
            .proxy
            .as_ref()
            .is_some_and(|p| p.domain == domain && p.port == external_port)
        {
            return Err(format!(
                "La receta activa no autoriza {domain}:{external_port}. Detén el proyecto y revísala con ese dominio."
            ));
        }
        let port = input.port;
        let secret = e
            .run
            .as_ref()
            .ok_or("El proyecto ya no está en marcha.")?
            .secret
            .clone();
        e.consumers.insert(domain.into());
        Ok(ProxyBinding {
            port,
            health_path: supervisor::health_path(&secret),
            secret,
        })
    }
    fn alive(&self, project_id: &str, secret: &str) -> bool {
        let Ok(entry) = self.entry(project_id) else {
            return false;
        };
        let Ok(mut e) = entry.lock() else {
            return false;
        };
        // Un fallo puntual de la sonda no basta: cuenta que el proceso propio siga vivo.
        e.run.as_mut().is_some_and(|run| {
            run.secret == secret
                && run.stopping.is_none()
                && matches!(run.child.try_wait(), Ok(None))
        })
    }
    fn release(&self, project_id: &str, domain: &str) {
        if let Ok(entry) = self.entry(project_id) {
            if let Ok(mut e) = entry.lock() {
                e.consumers.remove(domain);
            }
        }
    }
}
