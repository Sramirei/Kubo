# Comparación funcional: phpMyAdmin y Kubo

Revisión: 1 de diciembre de 2026. phpMyAdmin administra **MySQL/MariaDB**;
Kubo implementa adaptadores locales separados; esta matriz detalla **PostgreSQL**. La comparación identifica
funciones útiles, no compatibilidad de motores, sintaxis ni paridad total.

## MySQL y MariaDB (2026-12-05)

| Lo más usado de phpMyAdmin | Kubo |
|---|---|
| Explorar bases, tablas y vistas; editar filas | Implementado |
| Estructura: bases, tablas, columnas, índices | Implementado para operaciones comunes; lo avanzado por SQL |
| Consultas SQL con varios resultados y cancelación | Implementado |
| Importar y exportar `.sql` | Implementado; ver [guía](MYSQL.md#archivos-sql) |
| CSV y respaldo propio con restauración | Implementado |
| Cuentas, contraseñas y privilegios por base | Implementado; privilegios globales, por tabla y roles por SQL |
| Procesos (con terminar), variables y estado | Implementado en lectura; cambiar variables por SQL |
| Búsqueda en datos, buscar y reemplazar | Pendiente |
| Formularios de vistas, rutinas, triggers y eventos | Pendiente; por SQL |
| Diseñador de relaciones | Pendiente para MySQL |
| Exportar a PDF, XML u hojas de cálculo | Pendiente |

## Referencias consultadas

- [Funciones oficiales de phpMyAdmin](https://docs.phpmyadmin.net/en/latest/intro.html).
- [Relaciones en phpMyAdmin](https://docs.phpmyadmin.net/en/latest/relations.html).
- [ALTER TABLE de PostgreSQL](https://www.postgresql.org/docs/18/sql-altertable.html).
- [CREATE INDEX de PostgreSQL](https://www.postgresql.org/docs/18/sql-createindex.html).

phpMyAdmin documenta administración de objetos y usuarios, consultas, importación,
exportación y relaciones. Sus funciones de diseñador, búsqueda global y objetos
programables ofrecen referencias para incrementos futuros de Kubo.

## Matriz de alcance

| Función de referencia | Estado de Kubo PostgreSQL |
|---|---|
| Navegación de bases, esquemas y tablas | Implementada; perfiles locales y sesiones PostgreSQL |
| Consultas y resultados múltiples | Implementados; cancelación y límites |
| CRUD de registros | Implementado; identidad de fila y control de concurrencia |
| Importación/exportación tabular | CSV implementado; no equivale a un respaldo SQL |
| Ver estructura de columnas | Implementado; tipos, NULL, valor predeterminado y PK |
| Crear tablas visualmente | Nuevo asistente: 1–128 columnas, tipos cerrados, una PK e IDENTITY entero |
| Crear esquemas visualmente | Nuevo asistente, incluidos esquemas sin tablas |
| Añadir, renombrar y eliminar columnas | Nuevo editor; borrado con confirmación y RESTRICT |
| Cambiar NULL de columnas existentes | Implementado con confirmación exacta y validación transaccional; protege PK/IDENTITY |
| Cambiar tipo de columnas existentes | Implementado para tipos cerrados y conversiones del motor, con confirmación y rollback; sin USING |
| Cambiar/quitar default de columnas existentes | Implementado: literal, NULL, fecha/hora actual; expresiones avanzadas e IDENTITY/generadas desde SQL |
| Catálogo de índices | Nuevo: definición, unicidad, primario, validez y vínculo con restricciones |
| Crear/eliminar índices visualmente | Nuevo: B-tree simple o compuesto de 1–32 columnas, opcional UNIQUE; borrado confirmado |
| Restricciones y relaciones | Nuevo catálogo PK/UNIQUE/CHECK/FK y otras restricciones nativas; incluye FK entrantes/salientes |
| Crear/editar restricciones y FK visualmente | Implementado: PK/UNIQUE compuestas, CHECK tipado, FK compuestas y acciones referenciales; reemplazo transaccional y RESTRICT |
| Renombrar/vaciar/eliminar tablas | Implementado; confirmación de operaciones destructivas |
| Administración de bases | Renombrar/eliminar implementados; protege bases del sistema y respeta sesiones externas |
| Backups y restauración | pg_dump/pg_restore custom con herramientas existentes, progreso/cancelación y base nueva; ver guía de respaldos |
| Usuarios, roles y privilegios | Catálogo y acciones de roles/login/membresías/permisos de tabla; passwords y atributos avanzados mediante SQL |
| Vistas, funciones, triggers y eventos | Catálogo de definiciones y edición explícita en SQL; PostgreSQL no tiene scheduler de eventos equivalente a MySQL |
| Diseñador de relaciones y consultas | Diagrama navegable con edición desde la tabla de origen; sin diseñador gráfico de consultas |
| Búsqueda global, seguimiento de estructura, favoritos SQL | Búsqueda de objetos, metadatos actuales y favoritos; sin seguimiento histórico de DDL |
| Exportación PDF/XML/ODS y otros formatos | CSV y formatos de respaldo por motor; formatos de oficina fuera de esta entrega local |
| MySQL/MariaDB, SQLite, MongoDB | Adaptadores separados implementados; ver sus guías y pruebas por versión |

## Diseño del incremento de estructura

Se amplía el adaptador PostgreSQL y se conservan React, TypeScript, Tauri y Rust.
Los callbacks del componente no dependen de IPC concreto. El catálogo y la
mutación utilizan el cliente de navegación y `browse_gate`; no comparten la
transacción abierta del editor SQL. No se añaden dependencias para estructura.

Se prefieren acciones tipadas frente a un cuadro de DDL libre: cada identificador
se valida por longitud UTF-8 y se cita como identificador SQL. Los tipos se
seleccionan de un enum y sus modificadores se validan numéricamente. Los defaults se limitan a literales citados o NULL/CURRENT_DATE/CURRENT_TIMESTAMP. No se
aceptan expresiones predeterminadas arbitrarias, fragmentos de SQL, métodos de índice ni
cláusulas aportadas por el formulario. Los tipos básicos se califican con
`pg_catalog`. Las definiciones complejas siguen disponibles en el editor SQL.

El catálogo muestra definiciones reales desde `pg_catalog`, sin datos de ejemplo.
La opción de editar considera tipo de relación y membresía en el rol propietario;
PostgreSQL decide los permisos efectivos al ejecutar cada DDL. Se rechazan los
esquemas `pg_*` e `information_schema` y se limita la edición a tablas ordinarias.
Vistas y tablas particionadas se administran desde SQL. Los catálogos se limitan a
2000 índices/restricciones; si se supera ese límite se informa, sin truncar en silencio.

Cada mutación se ejecuta dentro de una transacción y revierte ante errores. Para
modificar una tabla existente se toma un bloqueo exclusivo antes de verificar y
aplicar la acción; esto también evita borrar un índice que ya no pertenece a la
tabla. Un índice ligado a una restricción no se elimina por esta vía. Los errores
se convierten al mensaje seguro común, sin exponer consultas, detalles de filas
ni credenciales. Se conservan los tiempos límite configurados de la sesión.

Los borrados requieren confirmación en UI y coincidencia exacta del nombre en el
backend. Se utiliza `RESTRICT`, nunca `CASCADE`, para dependencias externas.
**PostgreSQL elimina automáticamente los índices y restricciones propios de una
columna al borrarla**, incluso con RESTRICT; el aviso explica esa consecuencia.
Los cambios pueden propagarse a tablas heredadas conforme a PostgreSQL. El bloqueo
puede interrumpir escrituras durante la operación; índices concurrentes, de
expresión, parciales o con otros métodos requieren SQL. No se promete ejecución
instantánea ni ausencia de bloqueos.

## Verificación y límites

Pruebas propias: `StructureEditor.test.tsx` cubre carga, reintento, permisos,
confirmaciones aceptadas/rechazadas, errores, nombres nuevos, tipos estructurados,
creación de tabla/esquema e invalidación de lecturas al cambiar la selección.
`structure_tests.rs` cubre quoting, validaciones, contrato JSON y acciones DDL.
La integración ignorada `structure_postgres_roundtrip` exige un clúster desechable,
la marca `KUBO_TEST_PG_ISOLATED=1` y un puerto distinto de 5432. Comprueba DDL real,
catálogo de relaciones, dependencias, protección de índices de restricciones,
rollback y denegación de permisos usando un rol sin privilegios.

La prueba de integración no debe ejecutarse contra bases personales. El script
`scripts/test-postgres.mjs` sirve de patrón para iniciar/detener un clúster privado
con los binarios PostgreSQL ya instalados; el filtro de Cargo debe seleccionar
`structure_postgres_roundtrip`. Las pruebas de componente usan callbacks de prueba;
no son evidencia de una sesión nativa. La verificación de estructura aquí se
realizó en macOS con PostgreSQL desechable; Linux y la interacción visual nativa
completa requieren sus smoke tests correspondientes.
