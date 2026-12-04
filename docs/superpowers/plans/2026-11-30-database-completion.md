# Completar el administrador de bases de datos

Objetivo confirmado por el propietario: completar estructura, respaldos y motores pendientes del administrador, manteniendo el resto del roadmap de Kubo fuera de esta ejecución.

Spec: docs/superpowers/specs/2026-11-28-databases-design.md.

## Restricciones globales
Local-first, sin cuentas, sin Docker obligatorio ni terminal para usuario final. React/TypeScript/Tauri/Rust existentes. No instalar software del sistema, no privilegios, no bases personales para QA. No datos simulados como evidencia real. Secretos fuera de argv, UI, registros y perfiles JSON. Cambios destructivos confirmados por destino y cancelación específica. Cada motor muestra solo capacidades implementadas.

### Task 1: Restricciones y relaciones PostgreSQL
Crear PK/UNIQUE compuestas, CHECK tipado básico y FK compuestas con destino explícito y acciones cerradas; renombrar, validar y eliminar restricciones propias con RESTRICT. Confirmación exacta, errores transaccionales y relación entrante de solo lectura desde tabla destino. Formulario conectado al IPC de estructura actual y pruebas aisladas.

### Task 2: Respaldos PostgreSQL
Own files: src-tauri/src/databases/backups.rs, src/features/databases/BackupPanel.tsx, respectivos tests nuevos y docs/POSTGRES_BACKUPS.md. El coordinador modifica lib.rs/build.rs/capabilities/client.ts/DatabaseWorkspace.tsx para integrar. Implementar pg_dump custom y pg_restore de herramientas existentes, nunca shell ni instalación. Selector nativo de archivo, publicación atómica, progreso por estado/bytes real, cancelación con propiedad de proceso, errores seguros, cierre limpio. Restaurar solo en base nueva confirmada para preservar bases existentes, rollback/limpieza de base creada si falla y no tiene conexiones ajenas. Validar versión, localhost, nombre/rutas, no sobrescribir archivo por inferencia. Integración con PostgreSQL desechable. No cambiar Cargo.toml sin coordinar.

### Task 3: Adaptador SQLite
Módulo nativo separado con driver mantenido, selector nativo para abrir/crear distintos, sesiones, estructura/datos/CRUD/SQL, cancelación, transacciones, copia consistente y restauración en archivo nuevo. Perfiles por ruta sin credenciales. UI por capacidades. Pruebas con archivos temporales y control de concurrencia. Registrar ADR del despacho por motor antes de integrar.

### Task 4: MySQL/MariaDB
Driver tipado local, perfiles seguros y UI por capacidades; bases/tablas/estructura, CRUD con PK/concurrencia, editor SQL/cancelación, DDL, exportación/importación/backup propios. Probar con binarios existentes o servicio desechable autorizado; no instalar servicios. No confundir MariaDB/MySQL con PostgreSQL.

### Task 5: MongoDB
Driver oficial, conexiones locales y Extended JSON preservando BSON, colecciones/documentos, CRUD y agregaciones, índices/validadores y respaldos documentales con consistencia explícita. No editor SQL. Pruebas aisladas sin bases personales ni instalación del sistema.

### Task 6: Administración y herramientas restantes
Administración local según capacidades: roles/permisos PostgreSQL, definiciones programables y diagrama navegable, favoritos/búsqueda e historial opcional/borrable y perfiles por motor. Para MySQL los objetos avanzados también se administran mediante SQL; MongoDB conserva su modelo documental. Separar funciones visuales, SQL explícito y restricciones reales. Cada flujo exige pruebas de UI y núcleo. Las conexiones remotas/TLS y nuevos formatos de exportación especializados pertenecen a la evolución posterior del diseño; no se amplía el alcance de red del administrador local para cerrar esta entrega.

### Task 7: Verificación final
Suites completas, integración por motor y smoke por plataforma disponible, revisión independiente de seguridad/concurrencia/rutas/cancelación. Actualizar matrices, alcance y evidencias. No marcar completo lo que requiera evidencia no disponible. No publicar ni mezclar ramas automáticamente.

## Cierre de implementación — 2026-12-01

Tareas 1–6 integradas en el código y validadas en macOS con los motores
locales disponibles. Tarea 7: suites frontend, Rust, Chrome, compilación nativa
macOS e integraciones desechables completadas; resultados y límites detallados
en [VALIDATION.md](../../VALIDATION.md). Quedan validaciones de Linux, Oracle
MySQL, selectores/WebView nativos y perfiles de los motores nuevos con almacén
seguro real. La auditoría independiente final quedó sin ejecutar por límite de
uso de agentes; no se presenta la revisión del coordinador como independiente.
No se publicaron instaladores ni se hizo merge automático.
