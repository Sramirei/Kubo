# Proyectos ejecutables y MCP operativo — plan de implementación

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans. Steps use checkbox syntax for tracking.

**Goal:** Arrancar proyectos Vite propios, servir estáticos/proxy y operar entornos desde MCP con aprobación verificable.
**Architecture:** Adaptadores tipados en Rust, supervisores con concesión por tubería y permisos por recurso. La UI y MCP reutilizan el núcleo; se conserva PHP y el registro anterior.
**Tech Stack:** Tauri 2, Rust 1.100.1, React/TypeScript, Apache 2.4, Node/npm y Vite del proyecto; sin dependencias nuevas del sistema.
**Spec:** `docs/superpowers/specs/2026-12-07-project-runtimes-mcp-design.md`, aprobado por el usuario.

## Global Constraints
- macOS/Linux operativos primero. Windows rechaza ejecución propia explícitamente.
- Sin instalaciones del sistema, cambios hosts, dependencias del proyecto ni bases personales.
- No ejecutar `startCommand` antiguo ni interpolar shell. Solo scripts Vite directos revisados, sin hooks ni wrappers.
- Node/npm resueltos por ruta absoluta; revisión incluye proveedor, manifiesto, lockfiles y configuración Vite acotados.
- Arranque 60s, SIGTERM 10s, SIGKILL 5s; logs 16 KiB y registros/configuración privados. Sin adoptar PID/puerto ni autoarrancar.
- HTTP en loopback/puertos altos; PHP conserva su sonda. HMR/SSE y Host validado para proxy.
- MCP conserva stdio, llavero y límites M1. Aprobación solo desde UI; planes opacos e idempotentes, revalidación por paso y revocación.
- Interfaz/documentación en español, commits convencionales en inglés, cambios y pruebas de la misma área.

## Review Focus
- Proveedor o manifiesto cambia entre revisión y arranque: rechazar sin ejecutar.
- Un puerto ajeno responde: no declararlo propio ni terminar su proceso.
- Cierre forzado del padre o script con descendientes: grupo propio sin huérfanos.
- Proxy con HTTP correcto pero HMR incorrecto: no anunciar compatibilidad sin prueba WebSocket real.
- Dos planes y revocación durante aplicación: sin doble creación ni compensación de recursos ajenos.

### Task 1: Núcleo Node/Vite y supervisor
**Files:** crear `src-tauri/src/project_runtime/{mod,manifest,supervisor,tests}.rs`; modificar solo declaración de módulo en `lib.rs`.
**Interfaces:** consume `projects::Project` y `discovery::environment_directories`, `probe::run`.
Produce tipos serde camelCase y API pública:
- `RuntimeInput { script: String, provider_id: String, port: u16, proxy: Option<ProxyEndpoint> }`; `ProxyEndpoint { domain: String, port: u16 }`.
- `Inspection { project_id, scripts: Vec<ScriptView>, providers: Vec<ProviderView>, reason: Option<String> }`; ScriptView `{name, command, supported, reason}`; ProviderView `{id,node,npm,nodeVersion,npmVersion}` (Rust campos snake_case).
- `Plan { project_id, input: RuntimeInput, revision, argv: Vec<String>, node, npm, reviewed_files: Vec<String> }`.
- `Status { project_id, state, url: Option<String>, error: Option<String>, recipe: Option<Plan> }`, state `stopped|starting|ready|stopping|error|uncertain`.
- `Manager::new(root:PathBuf)->Result<Self,String>`; `inspect(&Project)->Result<Inspection,String>`; `preview(&Project,RuntimeInput)->Result<Plan,String>`; `start(&Project,RuntimeInput,reviewed:&str)->Result<Status,String>`; `status(&str)->Result<Status,String>`; `stop(&str)->Result<Status,String>`; `logs(&str)->Result<String,String>`; `shutdown(&self)`; `run_mode()->Option<i32>`.
- `start` only called after local UI consent or trusted M2 approval. No agent-provided boolean is an approval.
- [ ] Write tests for manifest limits, direct Vite scripts, hooks/wrappers rejection, stable review hashes and mutation invalidation; watch them fail.
- [ ] Implement bounded reads (package/config 1 MiB, lockfiles 8 MiB each), maximum 128 scripts, providers max16, canonical paths, SHA256 revision. Resolve npm through selected Node explicitly; probe outside project with bounded time.
- [ ] Implement private generated Vite config wrapper plus unpredictable health endpoint. Do not modify project files. Preserve user config while forcing loopback, strictPort, bounded host/origin and optional proxy HMR. Support tested Vite major versions explicitly.
- [ ] Implement supervisor process group and pipe lease, bounded stop, log ring, persisted reviewed recipe without PID. Validate input again in supervisor. Keep actual ownership anchor alive until termination.
- [ ] Test real disposable Vite with available project Vite dependency (no installation): launch/HTTP nonce, port conflict preserving listener, change rejection, stop/restart and forced-parent exit. Tests needing actual Vite may be ignored by default with explicit runner; never silently pass without fixture.
- [ ] Run `cargo test --locked --lib` and strict Clippy (shared target permitted); commit owned files only.

### Task 2: UI e IPC de proyectos
**Files:** `project_runtime_commands.rs`, `lib.rs`, `build.rs`, capability, `src/features/projects/{runtime.ts,RuntimePanel.tsx,RuntimePanel.test.tsx,Projects.tsx,projects.css}`, `tests/projects-runtime.spec.ts`.
**Interfaces:** Task1 types; expose `project_runtime_inspect`, `_preview`, `_start {id,input,revision,consent}`, `_status {id}`, `_stop {id}`, `_logs {id}`, `_open {id}`. Resolve id from projects registry for every mutation; block save/remove of running or uncertain project.
- [ ] UI tests first: inspect, choose recipe, preview argv/provider/files, explicit consent, start, error/review changed, stop/restart/logs; no calls on merely opening Projects or mounting unrelated sections.
- [ ] Add typed client and compact RuntimePanel behind each project's Entorno button, preserving reference startCommand and original aesthetics. Poll status only while panel open; button availability follows actual state.
- [ ] Wire managed state at app data/project-runtimes, supervisor mode before GUI and shutdown on app exit. Explicit Window main permissions; external webpages cannot call commands.
- [ ] Open only a verified ready URL produced by backend; no arbitrary URL input. Prevent forgetting/changing active project identity.
- [ ] Run frontend suite/lint/build, Rust suite/fmt/Clippy, renderer Chrome flow; document real versus simulated evidence and commit.

### Task 3: Dominios estáticos y proxy en núcleo
**Files:** domains module/types/provider/config/tests, runtime proxy lease methods as needed, ADR0018.
**Interfaces:** extend DomainInput/Config with defaulted `target: DomainTarget`, tagged `kind` camelCase, variants `Php`, `Static {spa:bool}`, `Proxy {projectId:String}`. Old records deserialize as Php. Proxy binds runtime project id and matching Plan.input.proxy; no arbitrary upstream.
- [ ] Tests first: old registry preserved, pure Apache static with fallback opt-in, protected files, Host rejection; PHP regressions remain unchanged.
- [ ] Implement Apache-only provider/config path. Static/proxy status uses `ready`, PHP keeps `php_ready`; reusable `is_running` checks both. No global Apache config includes or edits.
- [ ] Add domain target creation/start IPC integration that resolves runtime binding under manager, acquires/releases consumer leases. Reject incompatible domain/port/config changes; forbid stopping runtime while a running proxy consumes it unless the same approved environment stops its domain first.
- [ ] Test actual Apache static, proxy health, streaming/SSE and WebSocket/HMR to actual Vite. Keep file/process preservation and shutdown regressions.
- [ ] Run full relevant Rust tests/fmt/Clippy; commit and record migration ADR.

### Task 4: UI de estáticos y proxy
**Files:** domains client/types/workspace/tests/CSS, runtime panel optional proxy endpoint fields, Chrome tests.
**Interfaces:** Task3 DomainTarget and ready status. Choose explicit project id from registry, not path/URL for proxy. Runtime recipe exposes optional domain + external port before approval.
- [ ] Tests first for PHP default, static folder+SPA, proxy selection/missing running recipe, validation errors, URL and status rendering.
- [ ] Implement target-specific form and provider availability; preserve existing domains/import/PHP settings (only PHP target).
- [ ] Verify responsive and native config errors without fake success; full frontend/lint/build plus focused Chrome and commit.

### Task 5: MCP M2 core, plans and operation lifecycle
**Files:** mcp types/state/native/protocol/tests and new bounded environment operations module; use runtime+domain APIs, project registry and no SQL execution.
**Interfaces:** Selection adds Project {projectId,operate:false by default}. NativeBackend resolves project identity. Tools `kubo_project_inspect`, `kubo_plan_environment`, `kubo_apply_plan`, `kubo_operation_status`, `kubo_project_stop`; resourceId remains opaque. Store authoritative plans server-side, never trust submitted plan body.
- [ ] Tests first: denied resource/read-only operation, no forged confirmation, changed/expired/revoked plan, simultaneous/double apply, compensation leaves prior resources untouched.
- [ ] Add plan with exact reviewed recipe and optional static/PHP/proxy domain, 30min expiry, max20 pending/client and200 global; generate hash and opaque ids bound to client/session/generation. UI approve RPC only local; tools cannot approve.
- [ ] Implement state machine awaitingApproval/approved/running/complete/error/revoked; idempotency returns same operation. Revalidate grants and runtime/domain revisions before each step, serialize incompatible resources and track created versus reused consumers.
- [ ] Apply only start own runtime/create+start domain or stop resources within explicit operate grant. No installs, hosts, CA, SQL or restore. Compensate only newly created unshared resources, report partial state.
- [ ] Extend tools metadata without secrets/paths/logs; enforce response bounds and native/protocol tests. Preserve all M1 compatibility, Windows rejection and activity privacy. Commit.

### Task 6: UI de permisos/aprobación y aceptación global
**Files:** agents settings/client/types/environment inbox/tests, mcp commands/lib/build/capabilities, scripts integration runner, docs.
**Interfaces:** Task5 plan review/approve/discard IPC plus snapshot plans and operations. Project sharing is separate from operation permission. A local checkbox/API flag from agent never approves.
- [ ] Tests first: exact target/argv/change summary, approve/discard, revocation, status/partial error, no secrets in history.
- [ ] Wire UI settings and recipe routine authorization only bound to unchanged reviewed revision; explicit approval for each new domain plan.
- [ ] Independently call stdio client with real disposable Vite+Apache to plan, UI-equivalent trusted approve, apply twice, inspect actual URL, revoke/stop; no production/user data.
- [ ] Run full frontend, scripts, build/lint, Rust/fmt/Clippy, native integrations, all e2e, PR rules and final independent review. Update README/ROADMAP/MCP/DOMAINS/VALIDATION with exact supported matrix and gaps; create draft PR. No merge/publish required by this feature request.
