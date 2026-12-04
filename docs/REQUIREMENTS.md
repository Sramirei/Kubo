# Requerimientos
| ID | Función | Criterio de aceptación propuesto |
|---|---|---|
| R01 | Dashboard | Detecta servicios reales y muestra versión, puerto y estado; distingue desconocido de detenido. |
| R02 | Servicios | Iniciar/detener/reiniciar individualmente o por grupo, con error accionable y logs. |
| R03 | Proyectos | Registrar carpeta, tecnología, comando de arranque y configuración; nunca borrar archivos originales sin confirmación. |
| R04 | Catálogo | Buscar, instalar y actualizar herramientas compatibles desde UI; mostrar tamaño, versión, progreso, origen y permisos; cancelar cuando sea seguro. |
| R05 | Lenguajes | Detectar runtimes instalados; proponer Node, PHP, Python y otros como catálogo ampliable. No reemplazar instalaciones externas. |
| R06 | Dominios | Crear y eliminar dominios .test con resolución local y configuración de servidor; detectar conflictos y revertir cambios propios. |
| R07 | Administrador de bases de datos | PostgreSQL, MySQL/MariaDB, SQLite y MongoDB mediante adaptadores: conexiones, exploración tabular/documental, CRUD, estructura, consultas, administración y respaldos según capacidades del motor. Confirmación destructiva, tipos precisos y manejo de concurrencia. |
| R08 | Backups | Crear/restaurar backups locales sin límite artificial, sujetos a disco disponible; avisar si restauración reemplaza datos. |
| R09 | Instalación inicial | Asistente tipo XAMPP para disponer de Apache/PHP/MySQL; decidir qué se incluye físicamente y qué se descarga con consentimiento. |
| R10 | Configuración | Rutas, puertos, preferencias y logs locales; cero cuenta obligatoria. |

No funcionales: operación offline cuando las dependencias estén disponibles, instalación reproducible, privacidad local, soporte de accesibilidad, recuperación de fallos, sin telemetría obligatoria. Nunca abrir servicios a la red por defecto. Los criterios son propuestas de implementación, no resultados de pruebas.

Alcance ampliado solicitado: [administrador de bases de datos](superpowers/specs/2026-11-28-databases-design.md). El diseño guía los adaptadores locales implementados; la matriz de capacidades y sus límites está en DATABASES.md. No se propone un visor limitado a lectura como producto final.

Estado R02, 2026-12-03: entrega B1 de PostgreSQL y Apache/PHP propios implementada.
MySQL/MariaDB, pausa segura y aceptación multiplataforma siguen pendientes; R02 no
se marca completo. Ver [SERVICES.md](SERVICES.md) y [VALIDATION.md](VALIDATION.md).
