use super::*;
use serde_json::{json, Value};
use tauri::Manager;
pub struct NativeBackend(pub tauri::AppHandle);
impl NativeBackend {
    pub async fn available(&self) -> Result<Vec<Available>, String> {
        let db = self.0.state::<crate::databases::DatabaseState>();
        let mut result = Vec::new();
        for c in db.agent_connections().await {
            result.push(Available {
                selection: Selection::Connection {
                    connection_id: c.id.clone(),
                },
                label: format!("PostgreSQL · {} / {} (propuestas)", c.name, c.database),
            });
            for t in db.catalog(&c.id).await? {
                result.push(Available {
                    selection: Selection::Table {
                        connection_id: c.id.clone(),
                        schema: t.schema.clone(),
                        table: t.name.clone(),
                    },
                    label: format!("{} / {}.{}", c.name, t.schema, t.name),
                });
            }
        }
        if let Ok(manager) = &self.0.state::<crate::DomainState>().0 {
            for d in manager.list()? {
                result.push(Available {
                    selection: Selection::Domain {
                        domain: d.config.domain.clone(),
                    },
                    label: format!("Dominio · {}", d.config.domain),
                });
            }
        }
        for view in crate::projects::list(&self.registry()?)? {
            result.push(Available {
                label: format!("Proyecto · {}", view.project.name),
                selection: Selection::Project {
                    project_id: view.project.id,
                    operate: false,
                },
            });
        }
        Ok(result)
    }
    fn registry(&self) -> Result<std::path::PathBuf, String> {
        Ok(crate::file_dialogs::config_dir(&self.0)?.join("projects.json"))
    }
}
impl Backend for NativeBackend {
    fn resolve<'a>(&'a self, selection: &'a Selection) -> BackendFuture<'a, Binding> {
        Box::pin(async move {
            let db = self.0.state::<crate::databases::DatabaseState>();
            match selection {
                Selection::Connection { connection_id } => {
                    let c = db.agent_connection(connection_id).await?;
                    Ok(Binding {
                        identity: format!("{}:{}:{}", c.id, c.database, c.port),
                        label: connection_label(&c),
                        kind: "connection".into(),
                    })
                }
                Selection::Table {
                    connection_id,
                    schema,
                    table,
                } => {
                    let connection = db.agent_connection(connection_id).await?;
                    let oid = db
                        .agent_identity(
                            connection_id,
                            &crate::databases::TableRef {
                                schema: schema.clone(),
                                name: table.clone(),
                            },
                        )
                        .await?;
                    Ok(Binding {
                        identity: oid.to_string(),
                        label: format!("{} / {schema}.{table}", connection_label(&connection)),
                        kind: "table".into(),
                    })
                }
                Selection::Domain { domain } => {
                    let manager = self.0.state::<crate::DomainState>();
                    let (epoch, _) = manager
                        .0
                        .as_ref()
                        .map_err(Clone::clone)?
                        .agent_status(domain)?;
                    Ok(Binding {
                        identity: epoch.to_string(),
                        label: domain.clone(),
                        kind: "domain".into(),
                    })
                }
                Selection::Project { project_id, .. } => {
                    let project = super::environment::project(&self.registry()?, project_id)?;
                    Ok(Binding {
                        identity: super::environment::identity(&project)?,
                        label: format!("Proyecto · {}", project.name),
                        kind: "project".into(),
                    })
                }
            }
        })
    }
    fn read<'a>(
        &'a self,
        resource: &'a Resource,
        allowed: &'a [Resource],
    ) -> BackendFuture<'a, Value> {
        Box::pin(async move {
            match &resource.selection {
                Selection::Table {
                    connection_id,
                    schema,
                    table,
                } => {
                    let targets = allowed
                        .iter()
                        .filter(|r| {
                            r.selection.connection_id() == Some(connection_id.as_str())
                                && r.view.kind == "table"
                        })
                        .filter_map(|r| {
                            r.identity
                                .parse::<u32>()
                                .ok()
                                .map(|oid| (oid, r.view.id.clone()))
                        })
                        .collect::<Vec<_>>();
                    let oid = resource
                        .identity
                        .parse()
                        .map_err(|_| "Recurso inválido.".to_owned())?;
                    self.0
                        .state::<crate::databases::DatabaseState>()
                        .agent_schema(
                            connection_id,
                            &crate::databases::TableRef {
                                schema: schema.clone(),
                                name: table.clone(),
                            },
                            oid,
                            &targets,
                        )
                        .await
                }
                Selection::Domain { domain } => {
                    let state = self.0.state::<crate::DomainState>();
                    let (epoch, value) = state
                        .0
                        .as_ref()
                        .map_err(Clone::clone)?
                        .agent_status(domain)?;
                    if resource.identity != epoch.to_string() {
                        return Err("El dominio cambió. Vuelve a compartirlo.".into());
                    }
                    Ok(value)
                }
                _ => Err("Selecciona una tabla o un dominio.".into()),
            }
        })
    }
    fn operations(&self) -> Option<std::sync::Arc<dyn super::operations::Environment>> {
        let runtime = self
            .0
            .state::<crate::project_runtime_commands::RuntimeState>();
        Some(std::sync::Arc::new(super::environment::NativeEnvironment {
            registry: self.registry().ok()?,
            // En Windows no hay administrador de entornos y las operaciones se rechazan.
            runtimes: runtime.manager.as_ref().ok()?.clone(),
            gate: runtime.gate.clone(),
            domains: self
                .0
                .state::<crate::DomainState>()
                .0
                .as_ref()
                .ok()?
                .clone(),
        }))
    }
    fn environment(&self) -> BackendFuture<'_, Value> {
        Box::pin(async move {
            let report = diagnostic_work(crate::diagnostics::inspect).await?;
            let report =
                serde_json::to_value(report).map_err(|_| "Diagnóstico inválido.".to_owned())?;
            let services=report["services"].as_array().ok_or("Diagnóstico inválido.")?.iter().map(|s|json!({"id":s["id"],"name":s["name"],"binaryStatus":s["binaryStatus"],"version":s["version"],"port":s["port"],"portStatus":s["portStatus"],"healthStatus":s["healthStatus"]})).collect::<Vec<_>>();
            Ok(
                json!({"platform":report["platform"],"architecture":report["architecture"],"services":services}),
            )
        })
    }
}
// This permit belongs to the actual blocking worker, not to its cancellable
// waiter. Dropping an MCP request must not allow unbounded native probe jobs.
static DIAGNOSTIC_SLOT: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(1);
async fn diagnostic_work<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<T, String> {
    let permit = DIAGNOSTIC_SLOT.try_acquire().map_err(|_| {
        "Hay un diagnóstico nativo en curso. Espera y vuelve a intentar.".to_owned()
    })?;
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        work()
    })
    .await
    .map_err(|_| "No se pudo completar el diagnóstico.".to_owned())
}
const SERVICE: &str = "dev.kubo.desktop.mcp";
pub struct NativeStore;
fn store_error() -> String {
    "No se pudo acceder a Keychain/Secret Service. Desbloquea el almacén seguro y vuelve a intentar. No se guardó la credencial en texto plano.".into()
}
impl SecretStore for NativeStore {
    fn set(&self, id: &str, token: &str) -> Result<(), String> {
        keyring::Entry::new(SERVICE, id)
            .map_err(|_| store_error())?
            .set_password(token)
            .map_err(|_| store_error())
    }
    fn get(&self, id: &str) -> Result<String, String> {
        keyring::Entry::new(SERVICE, id)
            .map_err(|_| store_error())?
            .get_password()
            .map_err(|_| store_error())
    }
    fn delete(&self, id: &str) -> Result<(), String> {
        match keyring::Entry::new(SERVICE, id)
            .map_err(|_| store_error())?
            .delete_credential()
        {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(_) => Err(store_error()),
        }
    }
}

fn connection_label(c: &crate::databases::ConnectionInfo) -> String {
    format!(
        "{} / {} ({}@{}:{})",
        c.name, c.database, c.user, c.host, c.port
    )
}
#[cfg(test)]
mod label_tests {
    use super::*;
    #[test]
    fn destinations_distinguish_equal_table_names() {
        let mut c = crate::databases::ConnectionInfo {
            id: "1".into(),
            name: "Dev".into(),
            host: "127.0.0.1".into(),
            port: 12345,
            database: "development".into(),
            user: "qa".into(),
            version: "test".into(),
        };
        let first = connection_label(&c);
        c.name = "Production".into();
        c.database = "production".into();
        let second = connection_label(&c);
        assert_ne!(first, second);
        assert!(first.contains("development"));
        assert!(second.contains("production"));
    }
}
#[cfg(test)]
mod cancellation_tests {
    use super::*;
    #[tokio::test]
    async fn cancelling_the_await_does_not_release_the_worker_slot() {
        let started = std::sync::Arc::new(tokio::sync::Notify::new());
        let (release, wait) = std::sync::mpsc::channel();
        let task = tokio::spawn({
            let started = started.clone();
            async move {
                diagnostic_work(move || {
                    started.notify_one();
                    wait.recv().unwrap();
                    1
                })
                .await
            }
        });
        started.notified().await;
        task.abort();
        let _ = task.await;
        let result = diagnostic_work(|| 2).await;
        release.send(()).unwrap();
        assert!(
            result.is_err(),
            "cancelled waiter must not release the native worker slot"
        );
        tokio::time::timeout(std::time::Duration::from_secs(2), async {
            loop {
                if diagnostic_work(|| 2).await.is_ok() {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
        })
        .await
        .unwrap();
    }
}
