# Edición de nulabilidad PostgreSQL

Objetivo: completar el cambio visual de NULL en columnas existentes dentro del diseño aprobado de bases de datos. Se conserva el IPC de estructura, la transacción y el bloqueo de tabla existentes; sin dependencias nuevas ni cambios de arquitectura.

- [x] Añadir regresiones de UI: confirmación, cancelar, error del servidor, actualización y protección de PK/IDENTITY.
- [x] Añadir contrato Rust `setNullable { name, nullable }`: identificadores citados y confirmación exacta `esquema.tabla.columna`, sin SQL aportado por el formulario.
- [x] Implementar SET/DROP NOT NULL y el control visual con advertencia de comprobación de datos y bloqueo. PostgreSQL aplica permisos, dependencias y restricciones.
- [x] Integración en clúster desechable: rechazar NULL existentes sin alterarlos, permitir ambas direcciones, rechazar PK/IDENTITY y rol sin permisos, preservar quoting y rollback.
- [x] Ejecutar suites frontend/Rust, integración, lint, build, fmt, Clippy y smoke Chrome; actualizar evidencia y alcance.

Fuera de este incremento: conversión de tipos, expresiones predeterminadas, relaciones, backups y nuevos adaptadores. No se borran ni rellenan valores NULL automáticamente. No se usan bases personales ni se instalan componentes del sistema.
