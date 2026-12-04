# Managed Services B1 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement task-by-task.

**Goal:** Operar PostgreSQL y Apache/PHP propios desde Inicio con salud/logs reales.
**Architecture:** Gestor Rust persistente con procesos supervisados del mismo ejecutable; DomainManager aislado para Apache y supervisor PG cerrado; UI React y comandos enumerados.
**Tech Stack:** Rust/Tauri/React/TypeScript, serde/getrandom/tempfile/libc existentes.
**Spec:** docs/superpowers/specs/2026-12-02-managed-services-design.md.

## Global Constraints

- Conservar todos los cambios locales. Rama propia, sin stash/reset ni instalaciones.
- macOS/Linux; solo instancias propias y loopback, sin hosts/privilegios/shell.
- Contraseña solo pipe transitorio; sin argv/env/archivo ni respuesta.
- Root privada/marker/IDs cerrados; no adopción de PID/puertos/data externos.
- B1 no cierra MySQL/MariaDB, pausa, catálogo ni paridad XAMPP completa.

## Review Focus

- Parent SIGKILL durante init/run: supervisor y workers terminan sin servicios ajenos afectados.
- Major cambiado, symlink, registro manipulado o inicialización incompleta: falla cerrado.
- Puerto ocupado entre comprobación y arranque: salud propia verificada, jamás matar al ocupante.
- Operación en curso al cerrar: ningún arranque posterior al shutdown, pipe siempre tiene dueño.
- Reiniciar con datos/transacción: persistencia real y aviso de rollback, sin borrar datadir.

## Task 1: Modelo, proveedores y supervisor PG
**Files:** src-tauri/src/services/{mod,storage,providers,supervisor,tests}.rs; lib.rs modo temprano.
**Interfaces:** Manager::new/provision/list/action/logs/shutdown; tipos de selección cerrados y snapshots sin password; supervisor solo root+ID+acción validados.
- [x] RED validación/rutas/propiedad y pruebas nativas ignoradas explícitas.
- [x] Modelo/registro atómico/proveedores y supervisor anclado; GREEN unitarias.
- [x] Integración desechable PG, autenticación, datos conservados, EOF/SIGKILL y puerto ajeno.

## Task 2: Apache, operaciones y comandos nativos
**Files:** services/manager.rs, services_commands.rs, lib.rs/build.rs/capabilities.
- [x] Pruebas de grupo/parcial/error/cierre y Apache real.
- [x] Reutilizar DomainManager sin alterar instancias existentes, estado/logs e IPC tipado.

## Task 3: Interfaz Inicio
**Files:** src/features/services/, App.tsx; integración mínima DatabaseHub/Workspace.
- [x] Tests RED de preparar/acciones/confirmación/errores/carga y metadata de conexión.
- [x] Controles con estilos existentes, selección de proveedor y validación; grupo solo propios.
- [x] Pruebas UI/browser, sin presentar fixture como evidencia nativa.

## Task 4: Verificar y documentar
- [x] Suites Rust/frontend, fmt/Clippy/lint/build desktop y regresiones existentes pertinentes.
- [x] Revisión fresca, fixes importantes con regresiones; documentar Minor/limitaciones.
- [x] VALIDATION, SERVICES, REQUIREMENTS/ROADMAP/PUBLIC_READINESS y aceptación con cobertura real.

Ejecución inline autorizada por el usuario. No mezclar cambios locales previos en commits.

## Evidencia de ejecución — 2026-12-03

Implementación y revisión independiente completadas en el checkout preservado.
Se conserva la validación de ventana nativa y plataformas adicionales como límite,
no como prueba pasada. Resultados de comandos y ejecutable en docs/VALIDATION.md.
