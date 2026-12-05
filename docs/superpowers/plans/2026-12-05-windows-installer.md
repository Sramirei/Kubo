# Windows Installer Implementation Plan

> **For agentic workers:** Use superpowers:executing-plans in this session. Track verification below.

**Goal:** Preparar un instalador Windows de prueba sin alterar los instaladores macOS/Linux.

**Architecture:** Conservar Tauri/React/Rust y los módulos actuales. Usar guardias de plataforma para dependencias Unix, errores explícitos en capacidades pendientes y configuración NSIS independiente. No publicar ni modificar la release pública.

**Tech Stack:** Tauri 2, Rust MSVC x64, React/TypeScript, Node 22, GitHub Actions.

**Spec:** `docs/superpowers/specs/2026-12-05-windows-installer-design.md`

## Global Constraints

- Windows 11 x64, instalación NSIS por usuario.
- Mantener macOS/Linux y su matriz de empaquetado existente.
- Sin instalaciones locales privilegiadas ni cambios en hosts o servicios externos.
- Sin fallback inseguro de credenciales ni simulación de procesos gestionados.
- Apache/PHP/MySQL/PostgreSQL propios en Windows son aceptación posterior.

## Review Focus

- Rutas Windows con espacios/Unicode y búsqueda de `.exe`, sin ejecutar scripts del PATH.
- Sondas con timeout que no dejen descendientes ni se bloqueen por pipes heredados.
- Servicios/MCP pendientes no deben escribir estado inseguro ni arrancar procesos.
- Artefactos Windows independientes no deben cambiar la selección pública DMG/DEB.
- Tests Unix deben conservarse y ejecutarse en sus plataformas, sin ejecutar fixtures POSIX en Windows.

### Task 1: Compatibilidad nativa y límites explícitos

**Files:** `src-tauri/src/{lib.rs,discovery.rs,diagnostics.rs,probe.rs}`, `src-tauri/src/{services,domains,mcp,installer}/`, `src-tauri/Cargo.toml`, `docs/adr/0014-windows-installer.md`.

**Interfaces:** Conservar todos los comandos IPC existentes. Añadir detección de ejecutables Windows y backend keyring Windows. Las capacidades Unix pendientes rechazan su inicialización/activación sin efectos laterales.

- [ ] Añadir tests de detección Windows, exclusión de scripts y rutas con espacios/Unicode; ejecutar y observar fallos.
- [ ] Adaptar detección, sondas, dependencias y guardias; probar inicialización indisponible sin escrituras en Windows.
- [ ] Ejecutar `cargo test --locked`, fmt y clippy locales; conservar tests Unix.

### Task 2: Empaquetado y artefactos independientes

**Files:** `src-tauri/tauri.windows.conf.json`, `src-tauri/icons/icon.ico`, `scripts/collect-installers.mjs`, `scripts/tests/release.test.mjs`, `.github/workflows/windows-installer.yml`.

**Interfaces:** El workflow genera únicamente un artefacto Windows con instalador, checksum y metadatos. El workflow de publicación actual y `verify-release.mjs` conservan DMG/DEB.

- [ ] Añadir prueba de recolección NSIS, archivo corrupto/obsoleto y separación de formatos; observar fallo antes de implementar.
- [ ] Añadir configuración NSIS, icono y workflow manual/reutilizable con tests Windows y smoke del binario.
- [ ] Ejecutar `node --test scripts/tests/*.test.mjs`, `npm test`, lint y build.

### Task 3: Verificación Windows y documentación

**Files:** `docs/INSTALLATION.md`, `docs/RELEASING.md`, `docs/VALIDATION.md`, `docs/ROADMAP.md`, plan y spec.

- [ ] Verificar compilación/tests/empaquetado en runner Windows si el acceso remoto lo permite; registrar diferencias frente a Windows 11 físico.
- [ ] Revisar diff completo, comprobar que macOS/Linux mantienen configuraciones y flujos; corregir regresiones.
- [ ] Registrar resultados reales y pendientes de apertura gráfica/instalación/desinstalación en Windows 11.

## Execution ledger

- Base: `11db734`, rama `fixed/windows-installer`; los archivos locales `.impeccable/` y `CLAUDE.md` se conservan intactos.
- Ruling: ejecutar en la rama aprobada del checkout actual para conservar dependencias y caches existentes; no crear otro worktree ni instalar toolchains locales.
- Ruling: autorización de implementación ya recibida; ejecutar las tareas sin otra pausa de aprobación. La release pública no se modifica.
