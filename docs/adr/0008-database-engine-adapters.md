# ADR 0008 — Adaptadores locales por motor

Estado: implementación incremental del alcance de motores aprobado en el diseño de bases de datos y reafirmado por el propietario el 30 de noviembre de 2026.

La vertical PostgreSQL existente conserva sesiones, IPC y perfiles. Los adaptadores SQLite, MySQL/MariaDB y MongoDB se añaden como módulos separados del núcleo y espacios de trabajo por capacidades dentro de la misma sección; no se obliga a BSON a adoptar SQL ni a un archivo SQLite a tener credenciales de servidor. El coordinador registra los IPC y selectores nativos; cada driver valida sus propios contratos. La navegación preserva los espacios ya montados para no perder sesiones al cambiar de motor.

Dependencias justificadas: rusqlite con SQLite incorporado y backup para abrir archivos sin instalación de servidor; mysql_async para protocolo MySQL/MariaDB; driver oficial mongodb para BSON y operaciones documentales. Sus versiones/licencias se registran con Cargo.lock y DEPENDENCIES.md. No se invoca shell para consultas ni se descargan/instalan servicios. Conexiones locales primero; no se abre acceso remoto sin TLS verificado.

Alternativa descartada: convertir toda la vertical PostgreSQL en un único adaptador genérico antes de tener los demás, por el riesgo de regresiones y suposiciones SQL. La unificación futura se limitará a contratos que los motores realmente compartan. No se muestran capacidades ni resultados de ejemplo como funciones reales.

Verificación: archivos temporales SQLite, clústeres desechables de motores existentes y pruebas de UI inyectables. Una fixture de driver no demuestra conexión real a MySQL/MongoDB; documentar cualquier ausencia de servidor o plataforma.

Decisión de integración: una única suscripción frontend a cierre de ventana coordina los motores. Varios listeners Tauri pueden destruir la ventana antes de que otro motor termine su confirmación; los workspaces registran estado/cierre en un coordinador común.

Se descarta introducir proxies del protocolo MySQL para desactivar capacidades del saludo. Los adaptadores usan drivers y herramientas soportadas. Las restauraciones de definiciones programables exigen archivos confiables y validación conservadora; no se anuncia un sandbox de SQL.
