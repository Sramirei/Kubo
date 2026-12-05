# Instalador Windows — propuesta inicial

Fecha: 2026-12-05. Estado: alcance aprobado por el propietario.
Condición explícita: conservar la creación futura de instaladores macOS, Linux y
Windows. Windows se añade de forma independiente; no sustituye la matriz actual.

Primer incremento implementado y aceptado en runner Windows Server 2022: build,
tests, NSIS, instalación Unicode, diagnóstico, apertura/cierre y desinstalación
conservando datos. Evidencia en [VALIDATION](../../VALIDATION.md) y
[registro](../../evidence/windows-preview-0259df2.json). Windows 11 real y el
stack propio siguen como aceptación y entregas posteriores.

## Objetivo y primer incremento

Llevar Kubo a Windows manteniendo Tauri 2, React y Rust, con instalación gráfica
y sin exigir terminal al usuario. El primer incremento será compatibilidad nativa
y empaquetado de la aplicación. La instalación de servidores tendrá su propia
aceptación posterior: un ejecutable de Kubo no prueba que el stack funcione.

## Enfoques

- **Propuesta: NSIS `.exe`, Windows 11 x64, por usuario.** Reutiliza el bundler de
  Tauri y permite un único formato inicial para instalación y desinstalación.
- MSI/WiX: alternativa para distribución administrada; se aplaza para evitar dos
  formatos de aceptación iniciales. No resuelve los bloqueos nativos existentes.
- Compilación cruzada desde macOS: Tauri la admite con limitaciones; se prefiere
  un runner Windows para compilar, ejecutar tests y generar evidencia nativa.

El agente propuso este enfoque tras inspeccionar el repositorio y el propietario
lo aprobó antes de implementar, con la condición de conservar macOS y Linux.
Windows 10, ARM64 y soporte empresarial quedan fuera de esta primera matriz.

## Bloqueos confirmados por inspección

- `src-tauri/src/mcp/bridge.rs` importa APIs Unix y usa sockets/permisos POSIX.
- `src-tauri/src/services/storage.rs` usa `libc::geteuid()` sin guardia en `socket`;
  el bloqueo del registro y la privacidad requieren una implementación Windows.
- `src-tauri/Cargo.toml` configura `keyring` para macOS/Linux, no Windows.
- Supervisores y proveedores dependen de rutas, sockets y procesos Unix; el
  supervisor de dominios rechaza expresamente plataformas no Unix.
- Los comandos de abrir URLs emplean `open`/`xdg-open` y necesitan adaptación.
- Solo existen catálogos/recetas de servidores para las plataformas actuales.
- Falta icono `.ico`; recolección y verificación de releases solo aceptan los
  formatos actuales. El verificador exige exactamente un DMG y un DEB.
- Algunas verificaciones de archivos en plataformas no Unix son más débiles;
  compilar no bastará para aceptar privacidad, identidad o resistencia a enlaces.

## Plan propuesto

1. Registrar ADR Windows aprobado y trabajar en rama `fixed/windows-installer`.
   Adaptar dependencias, detección `.exe`, rutas y apertura de archivos/URLs.
2. Aislar implementaciones Unix y añadir equivalentes Windows seguros: almacén
   de credenciales, archivos privados/bloqueos y control de procesos propios.
   MCP y servicios sin implementación aceptada deben devolver indisponibilidad
   explícita; nunca degradar la protección de credenciales ni simular éxito.
3. Añadir configuración NSIS por usuario, icono ICO derivado de la marca existente
   y manejo de WebView2. Propuesta inicial: bootstrapper incrustado; si falta el
   runtime, su instalación requiere conexión. No prometer instalación offline.
4. Añadir workflow Windows con compilación MSVC, tests nativos compatibles y
   artefacto de prueba con SHA256 y commit. Mantenerlo separado de la release
   pública actual hasta aceptar Windows; no reutilizar su versión para publicar.
5. Adaptar y verificar paquetes Apache/PHP, MySQL y PostgreSQL, sus licencias,
   dependencias y ciclo de vida. Sus fuentes/hashes se elegirán antes de incluirlos.

## Aceptación y límites

- Primer incremento: build y tests en Windows, instalación por usuario, apertura
  real de la ventana, diagnóstico, acceso SQLite y desinstalación conservando datos.
- Probar rutas con espacios y caracteres no ASCII; verificar permisos/bloqueos,
  procesos huérfanos y errores accionables para capacidades aún no disponibles.
- Prueba posterior de stack en Windows 11 limpio: preparar, iniciar, consultar,
  detener y volver a abrir sin tocar XAMPP/Laragon ni bases personales.
- Mantener tests/lint/build y matriz nativa macOS/Linux para detectar regresiones.
- Compilar en un runner Windows Server no demuestra aceptación de Windows 11.
- No hay certificado Windows configurado: declarar estado de firma en el artefacto.
  No publicar un instalador ni anunciar soporte completo antes de la aceptación.

La revisión inicial anterior a la aprobación solo inspeccionó código y
documentación. La implementación posterior usa runners Windows para compilar y
probar; sus resultados se registran en `docs/VALIDATION.md`. El entorno local es
macOS: no se instalan herramientas del sistema ni se modifican servicios o
archivos personales para esta entrega.

## Referencias oficiales consultadas

- https://v2.tauri.app/distribute/windows-installer/
- https://v2.tauri.app/start/prerequisites/
