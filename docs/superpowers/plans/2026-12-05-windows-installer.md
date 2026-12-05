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

- [x] Añadir tests de detección Windows, exclusión de scripts y rutas con espacios/Unicode; ejecutar y observar fallos.
- [x] Adaptar detección, sondas, dependencias y guardias; probar inicialización indisponible sin escrituras en Windows.
- [x] Ejecutar `cargo test --locked`, fmt y clippy locales; conservar tests Unix.

### Task 2: Empaquetado y artefactos independientes

**Files:** `src-tauri/tauri.windows.conf.json`, `src-tauri/icons/icon.ico`, `scripts/collect-installers.mjs`, `scripts/tests/release.test.mjs`, `.github/workflows/windows-installer.yml`.

**Interfaces:** El workflow genera únicamente un artefacto Windows con instalador, checksum y metadatos. El workflow de publicación actual y `verify-release.mjs` conservan DMG/DEB.

- [x] Añadir prueba de recolección NSIS, archivo corrupto/obsoleto y separación de formatos; observar fallo antes de implementar.
- [x] Añadir configuración NSIS, icono y workflow manual/reutilizable con tests Windows y smoke del binario.
- [x] Ejecutar `node --test scripts/tests/*.test.mjs`, `npm test`, lint y build.

### Task 3: Verificación Windows y documentación

**Files:** `docs/INSTALLATION.md`, `docs/RELEASING.md`, `docs/VALIDATION.md`, `docs/ROADMAP.md`, plan y spec.

- [x] Verificar compilación/tests/empaquetado en runner Windows si el acceso remoto lo permite; registrar diferencias frente a Windows 11 físico.
- [x] Revisar diff completo, comprobar que macOS/Linux mantienen configuraciones y flujos; corregir regresiones.
- [x] Registrar resultados reales y pendientes de apertura gráfica/instalación/desinstalación en Windows 11.

## Execution ledger

- Base: `11db734`, rama `fixed/windows-installer`; los archivos locales `.impeccable/` y `CLAUDE.md` se conservan intactos.
- Ruling: ejecutar en la rama aprobada del checkout actual para conservar dependencias y caches existentes; no crear otro worktree ni instalar toolchains locales.
- Ruling: autorización de implementación ya recibida; ejecutar las tareas sin otra pausa de aprobación. La release pública no se modifica.
- Implementación en `7219572`, `5545098`, `0e6f64c` y `d3df3db`; revisión independiente de solo lectura y correcciones de herencia de handles, Python y búsqueda de herramientas PostgreSQL aplicadas.
- Verificación local: 135 tests web, 101 tests Rust/38 ignorados, nueve tests de scripts, fmt, clippy estricto, lint, build web y build de escritorio macOS debug correctos.
- Windows `47542207898`: compilación nativa correcta, 71 tests correctos/2 fallidos/24 ignorados. Se corrigió el fixture de salida acotada: libtest intentaba imprimir tras el cierre esperado del pipe.
- Windows `47542978447`: 72 correctos/1 fallido/24 ignorados. El único fallo exigía Closed donde una sonda acotada devolvía legítimamente Unknown en Windows. Se conserva el plazo original de 180ms y el rechazo a inventar Closed de un timeout; Unix mantiene su prueba exacta de rechazo.
- Ejecución actual sobre `d3df3db`: Windows `47543641284`, matriz macOS/Linux/web `47543641233`. No declarar aceptación hasta consultar sus resultados y el artefacto real.
- Ruling: `rmcp` pasa a dependencia exclusiva Unix mientras Windows no tiene transporte; se conservan tests de permisos compartidos y solo se permiten símbolos MCP sin consumidor Windows dentro de sus módulos pendientes. No se relaja clippy globalmente.
- Matriz `47543641233` terminada en verde: macOS ARM/Intel, Linux x64 y web (135 unitarios y 210 e2e). Incluye empaquetado/aceptación del asistente macOS ARM y aceptación del stack/supervisores/MCP/WebKit Linux. Conservar esta evidencia; no repetirla por cambios documentales o del helper de smoke Windows.
- Windows `47543641284` y `47545045223`: 73 tests/24 ignorados, clippy y Credential Manager correctos; NSIS x64 optimizado generado. La aceptación de release falló porque Node tenía `version:null`. El informe conservado en `47545045223/windows-native-evidence` mostró también PHP/MySQL/MongoDB con error de plazo; PostgreSQL/Python sí verificaban versiones.
- `0259df2`: hipótesis verificada por nuevo test rojo/verde de presupuesto: Windows permite 8s de arranque de versiones; macOS/Linux conservan 1500ms y XAMPP/macOS 12s. Los puertos conservan 180ms. Local: 102 tests/38 ignorados y clippy/lint correctos. El resultado real de Node aún debe verificarse; no confundir el test de presupuesto con aceptación del binario.
- Ejecución actual Windows: `47546698140` sobre `0259df2`, disparada manualmente para preservar la matriz macOS/Linux finalizada. Está compilando NSIS. La caché Windows se separó en `windows-preview-release-v1` para poder guardar dependencias optimizadas; la caché anterior era una coincidencia exacta inmutable creada antes del primer build release.
- Pendientes para cerrar: Node real en release, NSIS instalado en ruta Unicode, apertura/cierre, desinstalación conservando datos, descarga del artefacto correcto y verificación SHA256; después actualizar VALIDATION/plan/spec y guardar documentación sin reiniciar CI por documentación solamente.

- Cierre: `47546698140` correcto sobre `0259df2`. 74 tests Windows/24 ignorados, clippy, credenciales, NSIS, diagnósticos de release e instalado, ruta Unicode, apertura/cierre, desinstalación y conservación de datos correctos. SHA256 descargado verificado. Registro persistente: `docs/evidence/windows-preview-0259df2.json`. Revisión final independiente sin hallazgos importantes.
- Estado: primer incremento del instalador de preview completo; Windows 11, usuario no administrador, NTFS, servidores propios, dominios y MCP quedan explícitamente pendientes, no como funcionalidades aceptadas.
