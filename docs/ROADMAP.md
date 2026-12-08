## Instalador Windows — 2026-12-05

Alcance aprobado: añadir Windows conservando macOS y Linux. Primer incremento:
aplicación nativa x64 y empaquetado NSIS por usuario, workflow de preview separado,
diagnóstico `.exe`, Credential Manager y rechazo explícito de capacidades Unix
pendientes. [ADR 0014](adr/0014-windows-installer.md) y
[plan](superpowers/plans/2026-12-05-windows-installer.md).

Este incremento pasó build/tests, empaquetado NSIS e instalación/ventana/cierre/
desinstalación conservando datos en Windows Server 2022. El artefacto se descargó
y verificó por SHA256. Mac ARM/Intel, Linux y web pasaron sus regresiones;
[evidencia y límites](VALIDATION.md).

La aceptación Windows 11, el stack Apache/PHP/MySQL/PostgreSQL propio, dominios y
MCP Windows siguen pendientes. La matriz de publicación actual conserva macOS
ARM y Ubuntu x64; no se declara Windows soportado por generar una configuración.

## Prerelease Linux — 2026-12-04

Portabilidad del stack Ubuntu22.04/24.04 x86_64 y publicación0.2.0-alpha.1 para
pruebas. Verificación en runners nuevos y pruebas WebKit del ejecutable nativo,
conservando macOS ARM15+. Matriz y resultado final en VALIDATION.md.
MariaDB instalable, actualización/desinstalación, Intel/ARM Linux y proyectos
continúan como entregas posteriores, sin prometer paridad universal.

## Incremento B2 — 2026-12-04

Asistente de primera apertura y Catálogo integrados con adquisición SHA256, preparación,
arranque y cancelación de Apache/PHP, MySQL y PostgreSQL opcional. Paquetes reales
para macOS Apple Silicon 15+. MySQL propio se suma a los controles B1.
Quedan la matriz Linux/Intel, MariaDB instalable, actualizaciones, desinstalación y
prueba completa de una máquina limpia. [INSTALLATION](INSTALLATION.md) y
[VALIDATION](VALIDATION.md). Los apartados fechados anteriores son históricos.

## Incremento B1 — 2026-12-03

Implementado el gestor de PostgreSQL y Apache/PHP propios en Inicio, con preparación,
start/stop/restart individual/grupo, logs y persistencia. Reutiliza proveedores existentes;
no es el catálogo ni el control de servicios externos. [SERVICES](SERVICES.md) y
[VALIDATION](VALIDATION.md) registran pruebas reales y límites. Siguiente incremento:
MySQL/MariaDB gestionados; después catálogo e instalación verificada. La propuesta
histórica de fase 2 con Node queda sustituida para esta vertical por B1 (ADR 0011).

# Roadmap propuesto

## Ampliación solicitada — 2026-12-02

El usuario pidió cerrar las cinco brechas de publicación y conectar sus agentes
mediante MCP. [PUBLIC_READINESS.md](PUBLIC_READINESS.md) concreta servicios,
instalación, proveedores, editor y publicación como entregas verificables.
El primer diseño propuesto es [MCP M1](superpowers/specs/2026-12-02-kubo-mcp-design.md):
conexión local a agentes externos, permisos por recurso, diagnóstico y propuestas
SQL sin ejecución automática. El diseño MCP M1/ADR 0010 fue aprobado explícitamente y se implementa en la rama
`fixed/mcp-m1`. El alcance y límites ejecutados se registran en MCP.md y VALIDATION.md.
No se declara ninguna de esas funciones completada por escribir el diseño.


Prioridad actual solicitada: Bases de datos. La primera vertical PostgreSQL está
implementada; el alcance completo y el orden de adaptadores están en
[administrador](DATABASES.md) y [diseño aprobado](superpowers/specs/2026-11-28-databases-design.md).
Incremento 2026-11-30: edición visual de nulabilidad de columnas existentes,
con confirmación y rollback verificados en PostgreSQL desechable. También están
implementados los cambios visuales de tipos y defaults literales/fecha/NULL, con
conversión validada por PostgreSQL. Se integran
restricciones/relaciones, respaldos PostgreSQL y adaptadores locales SQLite,
MySQL/MariaDB y MongoDB con formatos propios. La aceptación por plataforma y los
límites de cada motor se registran en VALIDATION.md; no implica paridad visual
universal ni actualización de los instaladores publicados.
El orden histórico siguiente se conserva como contexto; no obliga a retrasar este módulo.
Seguimiento de la primera entrega: [plan](IMPLEMENTATION_PLAN.md) y
[evidencias](VALIDATION.md). El control de servicios y las instalaciones no forman
parte del diagnóstico inicial. CI configurada no equivale a Linux validado.

1. Fundaciones: ADR de stack, scaffold Tauri/React, CI macOS/Linux, navegación y tema fiel al prototipo. Validar compilación real.
2. Servicios: detección y ciclo de vida de un servicio gestionado, logs, conflictos de puertos y pruebas. Después Apache/PHP/MySQL y asistente inicial.
3. Proyectos y runtimes: registro de carpetas, detección de versiones, catálogo con instalación verificada y rollback.
4. Dominios: .test, gestión segura de configuración y reversión.
5. Bases de datos: MySQL y SQLite primero como propuesta de entrega incremental; después PostgreSQL y MongoDB; backup/restauración.
6. Distribución: instaladores, licencias, firma, pruebas por SO, documentación pública y release.

Cada fase exige aceptación verificable, tests y registro de limitaciones. El orden es recomendado, no compromiso de fechas. Mantener funcionalidades pendientes explícitas.

La integración siguiente se concreta en [plan de fase 2](PHASE_2_PLAN.md): empezar
por un proceso propio con Node existente y mantener separadas las instalaciones
y bases de datos externas del usuario.

## Entornos de proyecto y MCP M2 (rama `feat/project-runtimes-mcp`)

Implementado según el [diseño](superpowers/specs/2026-12-07-project-runtimes-mcp-design.md):
proyectos Vite, dominios estáticos y proxy, y planes de agente con aprobación. Pendiente antes
de publicar: probar en macOS con la ventana nativa y un cliente MCP real; compilar el Apache
propio con `mod_proxy_http`; verificar la compilación de Windows en CI.
