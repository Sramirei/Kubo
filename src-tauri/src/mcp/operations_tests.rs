use super::operations::{Check, DomainStep, Environment, Observed, Prepared, RuntimeStep, Site};
use super::tests::MemoryStore;
use super::*;
use crate::domains::{DomainInput, DomainTarget};
use crate::project_runtime::{Plan, ProxyEndpoint, RuntimeInput};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    sync::{Arc, Condvar, Mutex},
    time::{Duration, Instant},
};

#[derive(Default)]
struct World {
    identity: String,
    revision: String,
    running: bool,
    generation: u64,
    domains: HashMap<String, Site>,
    log: Vec<String>,
    fail_domain_start: bool,
    /// Operación que se detiene hasta `release`.
    pause: Option<&'static str>,
    paused: bool,
}
struct Fake {
    world: Mutex<World>,
    gate: Condvar,
}
impl Fake {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            world: Mutex::new(World {
                identity: "v1".into(),
                revision: "r1".into(),
                ..World::default()
            }),
            gate: Condvar::new(),
        })
    }
    fn step(&self, name: &'static str) {
        let mut w = self.world.lock().unwrap();
        w.log.push(name.into());
        if w.pause == Some(name) {
            w.paused = true;
            while w.pause.is_some() {
                w = self.gate.wait(w).unwrap();
            }
        }
    }
    fn wait_paused(&self) {
        let until = Instant::now() + Duration::from_secs(3);
        while !self.world.lock().unwrap().paused {
            assert!(Instant::now() < until, "la operación no llegó a la pausa");
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    fn release(&self) {
        self.world.lock().unwrap().pause = None;
        self.gate.notify_all();
    }
    fn log(&self) -> Vec<String> {
        self.world.lock().unwrap().log.clone()
    }
}
impl Environment for Fake {
    fn identity(&self, _: &str) -> Result<String, String> {
        Ok(self.world.lock().unwrap().identity.clone())
    }
    fn inspect(&self, _: &str) -> Result<Value, String> {
        Ok(json!({"adapter":"vite"}))
    }
    fn prepare(&self, id: &str, request: &EnvironmentRequest) -> Result<Prepared, String> {
        let w = self.world.lock().unwrap();
        let runtime = request.runtime.as_ref().map(|r| RuntimeStep {
            recipe: Plan {
                project_id: id.into(),
                input: RuntimeInput {
                    script: r.script.clone(),
                    provider_id: "node".into(),
                    port: r.port,
                    proxy: request.domain.as_ref().map(|d| ProxyEndpoint {
                        domain: d.name.clone(),
                        port: d.port,
                    }),
                },
                revision: w.revision.clone(),
                argv: vec!["/secret/node".into()],
                node: "/secret/node".into(),
                npm: "/secret/npm".into(),
                reviewed_files: vec!["package.json".into()],
            },
            starts: !w.running,
            generation: w.running.then(|| w.generation.to_string()),
        });
        let domain = request.domain.as_ref().map(|d| DomainStep {
            input: DomainInput {
                domain: d.name.clone(),
                project_path: "/secret/project".into(),
                port: d.port,
                provider_id: "apache".into(),
                target: DomainTarget::Proxy {
                    project_id: id.into(),
                },
            },
            creates: !w.domains.contains_key(&d.name),
            root: "/secret/project".into(),
            generation: w.domains.get(&d.name).map(|s| s.generation),
            running: w.domains.get(&d.name).is_some_and(|s| s.running),
        });
        Ok(Prepared { runtime, domain })
    }
    fn runtime(&self, _: &str) -> Result<Observed, String> {
        let w = self.world.lock().unwrap();
        Ok(Observed {
            generation: w.running.then(|| w.generation.to_string()),
            state: if w.running { "ready" } else { "stopped" }.into(),
            revision: w.running.then(|| w.revision.clone()),
            url: w.running.then(|| "http://127.0.0.1:5173/".into()),
        })
    }
    fn verify_recipe(&self, recipe: &Plan, generation: &str) -> Result<(), String> {
        let w = self.world.lock().unwrap();
        if !w.running || w.generation.to_string() != generation || w.revision != recipe.revision {
            return Err("changed".into());
        }
        Ok(())
    }
    fn start_runtime(&self, _: &str, _: &Plan, check: &Check<'_>) -> Result<String, String> {
        check()?;
        self.step("startRuntime");
        let mut w = self.world.lock().unwrap();
        w.running = true;
        w.generation += 1;
        Ok(w.generation.to_string())
    }
    fn stop_runtime(&self, _: &str, generation: &str, check: &Check<'_>) -> Result<(), String> {
        check()?;
        if self.world.lock().unwrap().generation.to_string() != generation {
            return Err("changed".into());
        }
        self.step("stopRuntime");
        self.world.lock().unwrap().running = false;
        Ok(())
    }
    fn domain(&self, name: &str) -> Result<Option<Site>, String> {
        Ok(self.world.lock().unwrap().domains.get(name).cloned())
    }
    fn create_domain(&self, step: &DomainStep, check: &Check<'_>) -> Result<u64, String> {
        check()?;
        let input = &step.input;
        self.step("createDomain");
        self.world.lock().unwrap().domains.insert(
            input.domain.clone(),
            Site {
                generation: 1,
                input: input.clone(),
                running: false,
                url: format!("http://{}:{}/", input.domain, input.port),
            },
        );
        Ok(1)
    }
    fn start_domain(&self, name: &str, g: u64, check: &Check<'_>) -> Result<u64, String> {
        check()?;
        if self.world.lock().unwrap().domains[name].generation != g {
            return Err("changed".into());
        }
        self.step("startDomain");
        let mut w = self.world.lock().unwrap();
        if w.fail_domain_start {
            return Err("/secret/path: puerto ocupado".into());
        }
        let site = w.domains.get_mut(name).ok_or("missing")?;
        site.running = true;
        site.generation += 1;
        Ok(site.generation)
    }
    fn stop_domain(&self, name: &str, g: u64, check: &Check<'_>) -> Result<(), String> {
        check()?;
        if self.world.lock().unwrap().domains[name].generation != g {
            return Err("changed".into());
        }
        self.step("stopDomain");
        self.world
            .lock()
            .unwrap()
            .domains
            .get_mut(name)
            .ok_or("missing")?
            .running = false;
        Ok(())
    }
    fn remove_domain(&self, name: &str, g: u64, check: &Check<'_>) -> Result<(), String> {
        check()?;
        if self.world.lock().unwrap().domains[name].generation != g {
            return Err("changed".into());
        }
        self.step("removeDomain");
        self.world.lock().unwrap().domains.remove(name);
        Ok(())
    }
}
struct Backed(Arc<Fake>);
impl Backend for Backed {
    fn resolve<'a>(&'a self, selection: &'a Selection) -> BackendFuture<'a, Binding> {
        Box::pin(async move {
            let _ = selection;
            Ok(Binding {
                identity: self.0.world.lock().unwrap().identity.clone(),
                label: "Proyecto · Tienda".into(),
                kind: "project".into(),
            })
        })
    }
    fn read<'a>(&'a self, _: &'a Resource, _: &'a [Resource]) -> BackendFuture<'a, Value> {
        Box::pin(async { Err("no".into()) })
    }
    fn environment(&self) -> BackendFuture<'_, Value> {
        Box::pin(async { Err("no".into()) })
    }
    fn operations(&self) -> Option<Arc<dyn Environment>> {
        Some(self.0.clone())
    }
}
struct Agent {
    state: State,
    backend: Backed,
    id: String,
    token: String,
    resource: String,
}
impl Agent {
    async fn new(operate: bool) -> Self {
        let store = Arc::new(MemoryStore::default());
        let state = State::new(store.clone());
        state.set_enabled(true).await.unwrap();
        let backend = Backed(Fake::new());
        let client = state
            .create(
                GrantInput {
                    name: "QA".into(),
                    environment: false,
                    proposals: false,
                    selections: vec![Selection::Project {
                        project_id: "p1".into(),
                        operate,
                    }],
                },
                &backend,
            )
            .await
            .unwrap();
        Self {
            token: store.get(&client.id).unwrap(),
            resource: client.resources[0].id.clone(),
            id: client.id,
            state,
            backend,
        }
    }
    fn world(&self) -> &Arc<Fake> {
        &self.backend.0
    }
    async fn call(&self, tool: &str, args: Value) -> Result<Value, String> {
        self.state
            .call(&self.id, &self.token, tool, args, &self.backend)
            .await
    }
    fn request(&self) -> Value {
        json!({"resourceId":self.resource,"runtime":{"script":"dev","port":5173},"domain":{"name":"tienda.localhost","port":8088,"type":"proxy"}})
    }
    async fn plan(&self) -> String {
        let plan = self
            .call("kubo_plan_environment", self.request())
            .await
            .unwrap();
        plan["planId"].as_str().unwrap().to_owned()
    }
    async fn apply(&self, plan: &str) -> Result<Value, String> {
        self.call("kubo_apply_plan", json!({"planId":plan})).await
    }
    async fn finished(&self, operation: &Value) -> Value {
        let until = Instant::now() + Duration::from_secs(3);
        loop {
            let status = self
                .call(
                    "kubo_operation_status",
                    json!({"operationId":operation["operationId"]}),
                )
                .await
                .unwrap();
            if status["status"] != "running" {
                return status;
            }
            assert!(Instant::now() < until, "{status}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    async fn stop_plan(&self) -> Value {
        self.call("kubo_project_stop", json!({"resourceId":self.resource}))
            .await
            .unwrap()
    }
    /// Pide detener, aprueba como lo haría la interfaz y espera el resultado.
    async fn stop(&self) -> Value {
        let plan = self.stop_plan().await;
        let id = plan["planId"].as_str().unwrap();
        self.state.approve_plan(id, false).unwrap();
        let operation = self.apply(id).await.unwrap();
        self.finished(&operation).await
    }
    async fn run(&self) -> Value {
        let plan = self.plan().await;
        self.state.approve_plan(&plan, false).unwrap();
        let operation = self.apply(&plan).await.unwrap();
        self.finished(&operation).await
    }
}

#[tokio::test]
async fn sharing_a_project_does_not_allow_operating_it() {
    let agent = Agent::new(false).await;
    assert!(agent
        .call("kubo_project_inspect", json!({"resourceId":agent.resource}))
        .await
        .is_ok());
    assert!(agent
        .call("kubo_plan_environment", agent.request())
        .await
        .is_err());
    assert!(agent
        .call("kubo_project_stop", json!({"resourceId":agent.resource}))
        .await
        .is_err());
    assert!(agent
        .call("kubo_project_inspect", json!({"resourceId":"0".repeat(32)}))
        .await
        .is_err());
    assert!(agent.world().log().is_empty());
}

#[tokio::test]
async fn only_the_local_approval_allows_execution() {
    let agent = Agent::new(true).await;
    let mut forged = agent.request();
    forged["confirmed"] = json!(true);
    assert!(agent.call("kubo_plan_environment", forged).await.is_err());
    let plan = agent.plan().await;
    assert!(agent
        .call("kubo_apply_plan", json!({"planId":plan,"confirmed":true}))
        .await
        .is_err());
    let waiting = agent.apply(&plan).await.unwrap();
    assert_eq!(waiting["status"], "awaitingApproval");
    assert!(waiting["operationId"].is_null());
    assert!(agent.world().log().is_empty());
    assert!(agent
        .call("kubo_approve_plan", json!({"planId":plan}))
        .await
        .is_err());
}

#[tokio::test]
async fn approved_plan_runs_once_and_never_exposes_paths() {
    let agent = Agent::new(true).await;
    let plan = agent.plan().await;
    agent.state.approve_plan(&plan, false).unwrap();
    let first = agent.apply(&plan).await.unwrap();
    let done = agent.finished(&first).await;
    assert_eq!(done["status"], "complete", "{done}");
    assert_eq!(done["url"], "http://tienda.localhost:8088/");
    assert_eq!(
        done["steps"],
        json!(["runtimeStarted", "domainCreated", "domainStarted"])
    );
    let second = agent.apply(&plan).await.unwrap();
    assert_eq!(second["operationId"], first["operationId"]);
    assert_eq!(
        agent.world().log(),
        ["startRuntime", "createDomain", "startDomain"]
    );
    assert!(!done.to_string().contains("/secret"));
    // La vista local sí muestra qué se ejecuta antes de aprobar.
    let local = serde_json::to_string(&agent.state.snapshot().operations).unwrap();
    assert!(local.contains("/secret/node"));
}

#[tokio::test]
async fn simultaneous_apply_shares_the_operation_and_blocks_incompatible_plans() {
    let agent = Agent::new(true).await;
    let first = agent.plan().await;
    let other = agent.plan().await;
    agent.state.approve_plan(&first, false).unwrap();
    agent.state.approve_plan(&other, false).unwrap();
    agent.world().world.lock().unwrap().pause = Some("startRuntime");
    let running = agent.apply(&first).await.unwrap();
    agent.world().wait_paused();
    assert_eq!(
        agent.apply(&first).await.unwrap()["operationId"],
        running["operationId"]
    );
    assert!(agent.apply(&other).await.is_err());
    let stop = agent.stop_plan().await;
    let stop = stop["planId"].as_str().unwrap();
    agent.state.approve_plan(stop, false).unwrap();
    assert!(agent.apply(stop).await.is_err());
    agent.world().release();
    assert_eq!(agent.finished(&running).await["status"], "complete");
}

#[tokio::test]
async fn revoking_stops_at_the_next_step_and_keeps_what_was_applied_visible() {
    let agent = Agent::new(true).await;
    let plan = agent.plan().await;
    agent.state.approve_plan(&plan, false).unwrap();
    agent.world().world.lock().unwrap().pause = Some("startRuntime");
    agent.apply(&plan).await.unwrap();
    agent.world().wait_paused();
    agent.state.revoke(&agent.id).await.unwrap();
    agent.world().release();
    let until = Instant::now() + Duration::from_secs(3);
    let view = loop {
        let view = agent.state.snapshot().operations.remove(0);
        if view.status != "running" {
            break view;
        }
        assert!(Instant::now() < until);
        std::thread::sleep(Duration::from_millis(5));
    };
    assert_eq!(view.status, "revoked");
    assert_eq!(view.steps, ["runtimeStarted"]);
    assert_eq!(agent.world().log(), ["startRuntime"]);
    assert!(agent.apply(&plan).await.is_err());
}

#[tokio::test]
async fn stale_expired_or_discarded_plans_do_not_run() {
    let agent = Agent::new(true).await;
    let rejected = agent.plan().await;
    agent.state.reject_plan(&rejected).unwrap();
    // El agente se entera del rechazo y no se ejecuta nada.
    let answer = agent.apply(&rejected).await.unwrap();
    assert_eq!(answer["status"], "rejected");
    assert!(answer["operationId"].is_null());
    assert!(agent.state.approve_plan(&rejected, false).is_err());

    let changed = agent.plan().await;
    agent.state.approve_plan(&changed, false).unwrap();
    agent.world().world.lock().unwrap().identity = "v2".into();
    assert!(agent.apply(&changed).await.is_err());
    agent.world().world.lock().unwrap().identity = "v1".into();

    let expired = agent.plan().await;
    agent.state.approve_plan(&expired, false).unwrap();
    agent.state.set_plan_ttl(Duration::ZERO);
    assert_eq!(agent.apply(&expired).await.unwrap()["status"], "expired");
    assert!(agent.world().log().is_empty());
}

#[tokio::test]
async fn an_environment_that_changed_after_approval_is_left_alone() {
    let agent = Agent::new(true).await;
    let plan = agent.plan().await;
    agent.state.approve_plan(&plan, false).unwrap();
    let theirs = DomainInput {
        domain: "tienda.localhost".into(),
        project_path: "/other".into(),
        port: 9000,
        provider_id: "apache".into(),
        target: DomainTarget::Php,
    };
    agent.world().world.lock().unwrap().domains.insert(
        "tienda.localhost".into(),
        Site {
            generation: 99,
            input: theirs,
            running: true,
            url: "http://other/".into(),
        },
    );
    let operation = agent.apply(&plan).await.unwrap();
    let done = agent.finished(&operation).await;
    assert_eq!(done["status"], "error");
    // Se compensa solo el proyecto iniciado por esta operación.
    assert_eq!(agent.world().log(), ["startRuntime", "stopRuntime"]);
    assert!(agent.world().world.lock().unwrap().domains["tienda.localhost"].running);
}

#[tokio::test]
async fn failure_compensates_only_what_the_operation_created() {
    let agent = Agent::new(true).await;
    agent.world().world.lock().unwrap().fail_domain_start = true;
    let done = agent.run().await;
    assert_eq!(done["status"], "error");
    assert!(!done.to_string().contains("/secret"));
    assert_eq!(
        agent.world().log(),
        [
            "startRuntime",
            "createDomain",
            "startDomain",
            "removeDomain",
            "stopRuntime"
        ]
    );

    // Con recursos previos no se detiene ni se elimina nada.
    agent.world().world.lock().unwrap().fail_domain_start = false;
    agent.run().await;
    {
        let mut w = agent.world().world.lock().unwrap();
        w.domains.get_mut("tienda.localhost").unwrap().running = false;
        w.fail_domain_start = true;
        w.log.clear();
    }
    let done = agent.run().await;
    assert_eq!(done["status"], "error");
    assert_eq!(done["steps"], json!(["runtimeReused"]));
    assert_eq!(agent.world().log(), ["startDomain"]);
}

#[tokio::test]
async fn stopping_waits_for_approval_and_touches_only_this_clients_domains() {
    let agent = Agent::new(true).await;
    agent.run().await;
    agent.world().world.lock().unwrap().log.clear();
    let plan = agent.stop_plan().await;
    assert_eq!(plan["status"], "awaitingApproval");
    assert_eq!(plan["action"], "stop");
    assert!(plan["operationId"].is_null());
    // Pedirlo otra vez no llena la bandeja.
    assert_eq!(agent.stop_plan().await["planId"], plan["planId"]);
    let id = plan["planId"].as_str().unwrap();
    assert_eq!(agent.apply(id).await.unwrap()["status"], "awaitingApproval");
    assert!(agent.world().log().is_empty());
    let local = agent.state.snapshot().operations.pop().unwrap();
    assert_eq!(local.stops, ["tienda.localhost"]);
    // Detener se aprueba cada vez.
    assert!(agent.state.approve_plan(id, true).is_err());
    agent.state.approve_plan(id, false).unwrap();
    let operation = agent.apply(id).await.unwrap();
    let done = agent.finished(&operation).await;
    assert_eq!(done["status"], "complete", "{done}");
    assert_eq!(agent.world().log(), ["stopDomain", "stopRuntime"]);
}

#[tokio::test]
async fn a_rejected_stop_leaves_everything_running() {
    let agent = Agent::new(true).await;
    agent.run().await;
    agent.world().world.lock().unwrap().log.clear();
    let plan = agent.stop_plan().await;
    let id = plan["planId"].as_str().unwrap();
    agent.state.reject_plan(id).unwrap();
    assert_eq!(agent.apply(id).await.unwrap()["status"], "rejected");
    assert!(agent.world().log().is_empty());
    let tools: Vec<_> = agent
        .state
        .snapshot()
        .activity
        .iter()
        .map(|a| a.tool.clone())
        .collect();
    assert!(tools.contains(&"plan_approved".to_owned()));
    assert!(tools.contains(&"plan_rejected".to_owned()));
}

#[tokio::test]
async fn routine_authorization_is_bound_to_the_reviewed_recipe() {
    let agent = Agent::new(true).await;
    let creating = agent.plan().await;
    // Crear un dominio exige aprobación cada vez, aunque se pida recordar.
    assert!(agent.state.approve_plan(&creating, true).is_err());
    agent.state.approve_plan(&creating, false).unwrap();
    let operation = agent.apply(&creating).await.unwrap();
    agent.finished(&operation).await;

    let reuse = agent.plan().await;
    agent.state.approve_plan(&reuse, true).unwrap();
    let again = agent
        .call("kubo_plan_environment", agent.request())
        .await
        .unwrap();
    assert_eq!(again["status"], "approved");
    agent.world().world.lock().unwrap().revision = "r2".into();
    agent.world().world.lock().unwrap().running = false;
    let changed = agent
        .call("kubo_plan_environment", agent.request())
        .await
        .unwrap();
    assert_eq!(changed["status"], "awaitingApproval");
}

#[tokio::test]
async fn pending_plans_are_bounded_and_requests_are_validated() {
    let agent = Agent::new(true).await;
    for body in [
        json!({"resourceId":agent.resource}),
        json!({"resourceId":agent.resource,"domain":{"name":"a.localhost","port":8088,"type":"proxy"}}),
        json!({"resourceId":agent.resource,"runtime":{"script":"dev","port":5173},"domain":{"name":"a.localhost","port":8088,"type":"static"}}),
        json!({"resourceId":agent.resource,"domain":{"name":"a.example.com","port":8088,"type":"php"}}),
        json!({"resourceId":agent.resource,"domain":{"name":"a.localhost","port":80,"type":"php"}}),
        json!({"resourceId":agent.resource,"domain":{"name":"a.localhost","port":8088,"type":"php","spa":true}}),
        json!({"resourceId":agent.resource,"domain":{"name":"a.localhost","port":8088,"type":"static","folder":"../.."}}),
        json!({"resourceId":agent.resource,"domain":{"name":"a.localhost","port":8088,"type":"static","path":"/etc"}}),
    ] {
        assert!(
            agent
                .call("kubo_plan_environment", body.clone())
                .await
                .is_err(),
            "{body}"
        );
    }
    for _ in 0..20 {
        agent.plan().await;
    }
    assert!(agent
        .call("kubo_plan_environment", agent.request())
        .await
        .is_err());
}

#[tokio::test]
async fn stop_leaves_a_domain_the_user_reconfigured_under_the_same_name() {
    let agent = Agent::new(true).await;
    agent.run().await;
    {
        let mut w = agent.world().world.lock().unwrap();
        w.domains.get_mut("tienda.localhost").unwrap().input.port = 9000;
        w.log.clear();
    }
    agent.stop().await;
    assert_eq!(agent.world().log(), ["stopRuntime"]);
}

#[tokio::test]
async fn closing_kubo_stops_operations_at_the_next_step() {
    let agent = Agent::new(true).await;
    let plan = agent.plan().await;
    agent.state.approve_plan(&plan, false).unwrap();
    agent.world().world.lock().unwrap().pause = Some("startRuntime");
    agent.apply(&plan).await.unwrap();
    agent.world().wait_paused();
    agent.state.halt();
    agent.world().release();
    let until = Instant::now() + Duration::from_secs(3);
    while agent.state.snapshot().operations[0].status == "running" {
        assert!(Instant::now() < until);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(agent.world().log(), ["startRuntime"]);
}

#[tokio::test]
async fn revoke_during_failed_start_does_not_compensate() {
    let agent = Agent::new(true).await;
    let plan = agent.plan().await;
    agent.state.approve_plan(&plan, false).unwrap();
    {
        let mut w = agent.world().world.lock().unwrap();
        w.pause = Some("startDomain");
        w.fail_domain_start = true;
    }
    agent.apply(&plan).await.unwrap();
    agent.world().wait_paused();
    agent.state.revoke(&agent.id).await.unwrap();
    agent.world().release();
    let until = Instant::now() + Duration::from_secs(3);
    loop {
        let view = agent.state.snapshot().operations.remove(0);
        if view.status != "running" {
            assert_eq!(view.status, "revoked");
            assert_eq!(
                agent.world().log(),
                ["startRuntime", "createDomain", "startDomain"]
            );
            break;
        }
        assert!(Instant::now() < until);
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[tokio::test]
async fn remembering_reuse_does_not_authorize_a_new_start() {
    let agent = Agent::new(true).await;
    agent.run().await;
    let reuse = agent.plan().await;
    agent.state.approve_plan(&reuse, true).unwrap();
    agent.world().world.lock().unwrap().running = false;
    let next = agent
        .call("kubo_plan_environment", agent.request())
        .await
        .unwrap();
    assert_eq!(next["status"], "awaitingApproval");
}

#[tokio::test]
async fn stop_cannot_target_a_restarted_runtime_or_domain() {
    for runtime in [true, false] {
        let agent = Agent::new(true).await;
        agent.run().await;
        let plan = agent.stop_plan().await;
        let id = plan["planId"].as_str().unwrap();
        agent.state.approve_plan(id, false).unwrap();
        {
            let mut w = agent.world().world.lock().unwrap();
            w.log.clear();
            if runtime {
                w.generation += 1;
            } else {
                w.domains.get_mut("tienda.localhost").unwrap().generation += 1;
            }
        }
        let op = agent.apply(id).await.unwrap();
        assert_eq!(agent.finished(&op).await["status"], "error");
        assert!(agent.world().log().is_empty());
    }
}

#[tokio::test]
async fn failed_start_preserves_replacements_during_compensation() {
    let agent = Agent::new(true).await;
    let plan = agent.plan().await;
    agent.state.approve_plan(&plan, false).unwrap();
    {
        let mut w = agent.world().world.lock().unwrap();
        w.pause = Some("startDomain");
        w.fail_domain_start = true;
    }
    let op = agent.apply(&plan).await.unwrap();
    agent.world().wait_paused();
    {
        let mut w = agent.world().world.lock().unwrap();
        w.domains.get_mut("tienda.localhost").unwrap().generation += 1;
        w.generation += 1;
    }
    agent.world().release();
    let result = agent.finished(&op).await;
    assert_eq!(result["status"], "error");
    assert_eq!(
        agent.world().log(),
        ["startRuntime", "createDomain", "startDomain"]
    );
    assert_eq!(
        result["steps"],
        json!([
            "runtimeStarted",
            "domainCreated",
            "compensationFailed",
            "compensationFailed"
        ])
    );
}
