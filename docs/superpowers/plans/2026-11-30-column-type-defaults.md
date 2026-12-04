# Edición de tipos y valores predeterminados

Continuación solicitada del editor de estructura aprobado. React/TypeScript → IPC existente → Rust/PostgreSQL; no se añaden dependencias ni se altera arquitectura.

- [x] Regresiones RED de contrato y UI: confirmación exacta, selección explícita de tipo, límites, default literal vacío/NULL/fecha, cancelación y errores.
- [x] Acciones `setColumnType { name, dataType }`, `setColumnDefault { name, value }`, `dropColumnDefault { name }`. `value` es enum cerrado literal/NULL/currentDate/currentTimestamp, sin expresiones SQL libres. Literales hasta 8192 bytes UTF-8, sin NUL, citados con escapes PostgreSQL independientes de standard_conforming_strings.
- [x] Reutilizar transacción, bloqueo, validación de identificadores y confirmación `esquema.tabla.columna`. Revalidar columna bajo bloqueo; IDENTITY y columnas generadas se administran desde SQL en este incremento.
- [x] Formulario por columna con tipo actual/default visibles, tipo nuevo sin preselección, validación de longitud/precisión/escala y advertencia de reescritura, bloqueos y redondeo. Aplicar tipo y default son operaciones separadas y explícitas. Nunca interpretar el default del catálogo como entrada literal editable.
- [x] Integración en clúster temporal: conversiones válidas, límites/rechazo y rollback, defaults reales de futuras filas sin cambiar anteriores, quoting/inyección, dependencias, permisos y protección IDENTITY/generadas.
- [x] Suites frontend/Rust, integración PostgreSQL, smoke Chrome, lint/build/fmt/Clippy; documentación de resultados y límites.

Tipos disponibles: el enum VisualType existente. Conversiones implícitas/de asignación del motor, sin USING ni CASCADE. PostgreSQL puede redondear numéricos y reescribir tablas; se advierte al confirmar. No se retiran defaults o restricciones automáticamente para forzar un cambio. Configuración de funciones, secuencias y expresiones arbitrarias permanece en SQL.
