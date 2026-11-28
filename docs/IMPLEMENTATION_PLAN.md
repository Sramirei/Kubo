# Plan de implementación de Kubo

Fecha: 2026-11-28. Especificación: `adr/0001-desktop-foundation.md`.
Ejecución en esta sesión, por entregas verificables. El usuario autorizó comenzar
la primera fase; no se extiende esa autorización a instalaciones de sistema.

## Fase 1 — Fundaciones y diagnóstico de solo lectura
1. Registrar revisión de referencias, ADR, dependencias y riesgos antes del scaffold.
2. Crear proyecto React/TypeScript/Vite y shell Tauri 2 dentro de esta carpeta.
   Separar `src/features/diagnostics` (contrato, transporte, UI) de `src-tauri/src`
   (IPC y detección). Mantener los materiales originales intactos.
3. Escribir pruebas de transporte web no disponible, carga/error/reintento,
   búsqueda, navegación y semántica de puerto abierto antes de implementar la UI.
4. Implementar detección Rust con pruebas de ejecutable ausente/no ejecutable,
   rechazo de rutas relativas, directorios conocidos y puerto loopback abierto/cerrado.
   Contrato: `inspect_environment() -> EnvironmentReport`, camelCase por IPC;
   estados de binario `detected/not_found/unknown`, puerto `open/closed/unknown`,
   proceso siempre `unknown`, versión `null`, ownership `external`.
5. Aplicar sidebar y tarjetas de las referencias, búsqueda Cmd/Ctrl+K, estados
   vacíos honestos, accesibilidad por teclado y adaptación de ventana.
6. Añadir CI macOS/Linux, tests/lint/build y smoke web; documentar resultados
   ejecutados frente a verificaciones nativas pendientes. No publicar release.

Aceptación: frontend compilado y probado; diagnóstico conectado por IPC sin
operaciones privilegiadas; pruebas Rust y compilación nativa registradas como
pendientes si falta toolchain. R01 queda parcial hasta identificar versiones y
salud del servicio. La fase no se declara completamente aceptada sin smoke nativo.

## Fallos que deben cubrir las pruebas
- Web sin Tauri: mensaje claro, nunca resultados inventados.
- Error IPC: error accionable, reintento y ninguna tarjeta obsoleta presentada como actual.
- Puerto ocupado por otro programa: nunca etiquetar el servicio como activo.
- Ejecutable no encontrado o ruta relativa: nunca afirmar que está desinstalado.
- Búsqueda sin resultados y navegación por teclado: conservar vía de recuperación.

## Siguientes fases
2. Un proceso gestionado por Kubo: inicio/parada/reinicio, logs acotados, propiedad,
   salud y conflictos; luego asistente Apache/PHP/MySQL y versiones verificadas.
3. Proyectos, configuración persistente y runtimes; catálogo firmado/verificado.
4. Dominios .test y reversión consentida de cambios propios.
5. Adaptadores MySQL/SQLite, consultas y backups; PostgreSQL/MongoDB después.
6. Empaquetado, licencias, firma, smoke por plataforma y publicación open source.

## Registro de ejecución
- Revisión inicial: todos los Markdown de docs y HTML leídos; PNG inspeccionado.
- Hay una imagen PNG, aunque el README de mockups menciona dos. No se inventa la faltante.
- No existe repositorio Git ni remoto al inicio. Se inicializará rama `feat/phase-1-foundation`.
- Pruebas y limitaciones finales: ver `VALIDATION.md`.
- ADR, scaffold, UI, diagnóstico, tests y CI implementados. 7 pruebas frontend,
  8 Rust y 3 smoke web pasan; lint, Clippy y build macOS pasan. Smoke macOS real
  comprobado por UI. CI/Linux siguen sin ejecución por ausencia de remoto/runner.

## Ampliación solicitada durante la implementación
Integrar siete recursos de marca; conectar el repositorio Sramirei/Kubo; documentar
contribuciones, gobernanza, funcionamiento e instalación; preparar instaladores y
borradores de release. Se resuelve primero la carga inicial y la validación remota,
y luego se activa la protección estricta para las contribuciones siguientes.
No se atribuyen resultados remotos hasta observarlos.
