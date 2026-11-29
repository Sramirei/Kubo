# Administrador de bases de datos — Implementation Plan

> For agentic workers: use superpowers:executing-plans. Implementación en esta sesión, con revisión final independiente.

Goal: entregar la vertical PostgreSQL completa de conexión, exploración, CRUD visual, estructura y SQL del diseño aprobado; conservar los demás adaptadores y respaldos como entregas posteriores explícitas.
Architecture: React/TypeScript, IPC restringido a la ventana main y sesiones PostgreSQL propiedad de Rust. Dos conexiones por sesión separan transacciones del editor de las ediciones visuales. Driver tokio-postgres: protocolo textual para SQL y parámetros para operaciones visuales.
Tech Stack: stack existente + tokio-postgres, Tokio y futures-util; sin nuevos requisitos del sistema.
Spec: docs/superpowers/specs/2026-11-28-databases-design.md (aprobado por el propietario).

## Global Constraints
- macOS/Linux; tema oscuro y composición del mockup; textos funcionales y tooltips.
- Primera vertical PostgreSQL. No prometer MySQL/SQLite/MongoDB ni respaldos antes de implementarlos y probarlos.
- Credenciales solo de sesión, localhost/loopback; no leer configs ni datos personales automáticamente.
- Confirmación de borrado, identidad inequívoca, control de concurrencia, errores sin secretos.
- SQL libre ejecutado explícitamente, con varios resultados, límite, cancelación y transacciones independientes del CRUD.

## Review Focus
- Identificadores con comillas, nombres no ASCII, tablas sin PK y particiones: no afectar otra fila.
- Ediciones concurrentes y valores truncados: no sobrescribir o guardar una previsualización incompleta.
- SQL con error parcial o timeout: no indicar que las escrituras previas se deshicieron.
- Respuestas de conexión/tabla obsoletas y edición pendiente: no mostrar datos de otro objeto.
- Conexiones cerradas, cancelación tardía y doble ejecución: no enviar una segunda operación a una sesión inválida.

### Task 1: Sesiones y exploración PostgreSQL
Files: src-tauri/src/databases/{mod.rs,types.rs,postgres.rs,tests.rs}, Cargo.toml/Cargo.lock, lib.rs/build.rs/capabilities/main.json.
Interfaces: db_connect(ConnectionInput)->ConnectionInfo; db_disconnect(id); db_catalog(id)->TableInfo[]; db_describe(id,table)->ColumnInfo[]; db_read(ReadInput)->DataPage. Valores string|null y marca truncated; RowIdentity contiene tableoid,ctid,xmin.
- [x] Escribir tests de host/identificador y conexión/integración aislada y observar RED.
- [x] Implementar sesiones y consultas parametrizadas, páginas 100 con proyección acotada.
- [x] Ejecutar tests Rust. Expected: pruebas de unidades verdes y prueba aislada verde con KUBO_TEST_PG_PORT.

### Task 2: Escrituras y editor SQL
Interfaces: db_mutate(MutationInput)->affected; db_execute(QueryInput)->QueryOutcome; db_cancel(id).
- [x] Escribir regresiones CRUD, conflicto xmin, PK ausente, SQL con resultados múltiples, transacción, error parcial y cancelación.
- [x] Implementar transacción atómica de una fila y SQL en conexión independiente. Timeout configurable 1–600s, máximo 500 filas/1MiB retenidos por ejecución, estado transaccional.
- [x] Ejecutar integración PostgreSQL aislada. Expected: CRUD verificado en el motor, conflictos no escriben, rollback y cancelación observados.

### Task 3: Espacio de trabajo React
Files: src/features/databases/{types.ts,client.ts,DatabaseWorkspace.tsx,ConnectionDialog.tsx,DataGrid.tsx,*.test.tsx,databases.css}, App.tsx/tests.
Interfaces: cliente tipado con métodos de las tareas anteriores; componentes inyectables en tests sin fallback simulado.
- [x] Tests de conexión, vacío, errores, tabla y edición; observar RED antes de componentes.
- [x] Implementar árbol, datos/estructura/SQL, paginación, orden/filtro, inspector, nueva fila/duplicar/borrar, cambios pendientes, confirmación, varios resultados y cancelación. Búsqueda contextual.
- [x] Pruebas UI, lint y build. Expected: verdes; vista web declara que necesita escritorio al conectar.

### Task 4: Validación, documentación y revisión
- [x] Smoke frontend actualizado; smoke nativo usa base temporal explícita mediante script de QA, nunca la base personal.
- [x] Fmt, clippy, tests Rust, UI, lint, build, Chrome y compilación Tauri.
- [x] ADR y docs de uso/alcance/evidencia, distinguiendo vertical PostgreSQL del resto pendiente.
- [x] Revisión independiente de los cinco casos de Review Focus; corregir problemas relevantes y verificar.

## Evidencia y decisiones de ejecución
Las pruebas y límites observados se registran en docs/VALIDATION.md. Primera
vertical PostgreSQL conforme al orden aprobado: otros motores y respaldos no se
recortan del producto, pero requieren sus entregas siguientes. Se corrigieron los
cinco hallazgos relevantes de la revisión independiente mediante regresiones.
La prueba completa de WebView Linux corresponde a CI; no se deduce de Chrome.
