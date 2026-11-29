# Roadmap propuesto

Prioridad actual solicitada: Bases de datos. La primera vertical PostgreSQL está
implementada; el alcance completo y el orden de adaptadores están en
[administrador](DATABASES.md) y [diseño aprobado](superpowers/specs/2026-11-28-databases-design.md).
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
