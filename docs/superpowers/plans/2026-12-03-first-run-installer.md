# First-run installer implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement task-by-task.

**Goal:** Instalar/preparar/verificar un stack local utilizable desde primera apertura y Catálogo.
**Architecture:** Catálogo compilado, almacén privado de componentes y trabajos Rust, proveedores gestionados y asistente React; empaquetado Apache/PHP reproducible.
**Tech Stack:** Rust/Tauri/React existentes; SHA256, HTTPS streaming y tar/gzip de bibliotecas mantenidas con versiones fijadas.
**Spec:** docs/superpowers/specs/2026-12-03-first-run-installer-design.md.

## Global Constraints
- Preservar checkout y datos ajenos; rama fixed/first-run-installer.
- Sin sudo/hosts/shell remoto ni instalaciones del sistema en esta sesión.
- HTTPS/SHA256 antes de extracción; IDs/puertos estructurados; secretos por pipe o driver exclusivamente.
- Catálogo disponible solo para paquetes reales; no inventar URLs/hashes ni asumir otra plataforma validada.

## Review Focus
- Truncamiento, redirects, hash incorrecto, symlinks/traversal/duplicados y bombas de expansión.
- Cancelar/cerrar entre verificación y publicación, reinicio con staging pendiente y lock compartido.
- Inicialización MySQL antes de contraseña, EOF del padre y ausencia de datos ajenos en rollback.
- Apache/PHP sin XAMPP/Homebrew en rutas con espacios y librerías portables.
- Repetición del asistente, fallos parciales y no declarar éxito por fixtures o puerto abierto.

## Task 1: Paquetes y almacén
**Files:** scripts/build-stack.mjs, scripts/stack-sources.json, src-tauri/resources/stack/, src-tauri/src/installer/{mod,catalog,archive,download,tests}.rs, Cargo.toml/build.rs.
- [x] Tests de integridad/rutas/lock/rollback y extracción/publicación verificados.
- [x] Fuentes/paquetes verificados, build Apache/PHP portable y catálogo macOS ARM fijado.

## Task 2: Proveedores y servicios
**Files:** services/{providers,manager,supervisor,tests}.rs, domains/{mod,supervisor,tests}.rs.
- [x] Paquetes nuevos en raíz temporal, fallos reales observados y corregidos.
- [x] Proveedores instalados, PHP-FPM supervisado, MySQL propio con contraseña/readiness y conservación.

## Task 3: Asistente/IPC
**Files:** installer_commands.rs/lib.rs/build.rs/capabilities, src/features/installer/, App.tsx, services UI.
- [x] Cobertura de selección/consentimiento/progreso/error/cancelación/repetición y UI funcional.
- [x] Primera apertura y Catálogo integrados; evidencia nativa separada de fixtures.

## Task 4: Verificación y entrega
- [x] Tests Rust/frontend, aceptación nativa desechable, browser, lint/fmt/Clippy/build y revisión independiente.
- [x] VALIDATION/INSTALLATION/DEPENDENCIES/ROADMAP/aceptación/ADR y límites por plataforma actualizados.
- [ ] Puerta de release: VM/equipo limpio, firma/notarización y matriz Linux/Intel.

Sin commits que mezclen el trabajo previo. Revisión del árbol actual cuando el rango HEAD no incluya los cambios locales.
