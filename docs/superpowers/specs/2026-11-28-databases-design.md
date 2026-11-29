# Bases de datos — administrador visual completo

Estado: diseño y mockup aprobados por el propietario. Primera vertical PostgreSQL
implementada; consultar [funciones y límites](../../DATABASES.md). El resto del
alcance mantiene sus entregas posteriores y no se presenta como implementado.

## Objetivo
Un administrador integrado en Kubo, comparable en uso a phpMyAdmin y adaptado a
cada motor soportado: PostgreSQL, MySQL/MariaDB, SQLite y MongoDB. Debe permitir
explorar datos bien estructurados, editar, ejecutar consultas y administrar objetos,
conexiones y respaldos. Sustituye la propuesta anterior limitada a lectura; lectura,
edición y consultas forman parte del producto, no un visor como alcance final.

El propietario prioriza este módulo sobre el control de servicios. Se conserva
Tauri/React/TypeScript/Rust, la estética macOS/iOS oscura y el producto gratuito,
open source y sin cuentas. No se inicia ni reinstala un motor por conectar a él.

## Experiencia común
- Conexiones creadas por el usuario: crear, probar, conectar, editar, desconectar
  y eliminar el perfil. Detectar un motor no equivale a autenticar una conexión.
- Árbol de conexiones, bases, esquemas, tablas o colecciones según el motor.
- Varias pestañas de trabajo conservan su conexión y objeto; un editor nunca
  ejecuta accidentalmente contra otra conexión al cambiar la selección global.
- Tabla de datos con encabezados y tipos, columnas redimensionables, ordenación,
  filtros tipados, búsqueda, paginación y selección de filas/celdas. La búsqueda
  global de esta sección filtra objetos; no redirige a Inicio.
- NULL, texto vacío, booleanos, fechas, binarios, JSON y números exactos se
  representan de forma distinta. Inspector para textos largos y valores anidados.
- Crear, editar, duplicar y eliminar registros. Edición de celdas y formulario de
  registro; cambios pendientes visibles, guardar y descartar. Importar/exportar
  selección, tabla o base según las capacidades reales del adaptador.
- Estructura: columnas/campos, tipos, valores predeterminados, claves, índices y
  relaciones. Crear, modificar, renombrar y eliminar objetos con una vista previa
  del cambio. Pestañas adicionales para vistas, triggers o rutinas cuando existan.
- Editor SQL para motores relacionales, con pestañas, resaltado, ejecutar selección
  o script, cancelar, múltiples resultados, errores, duración y filas afectadas.
- Editor de filtros, proyecciones, ordenación y operaciones documentales para
  MongoDB; no se presenta un editor SQL como si MongoDB usara ese lenguaje.
- Historial de consultas opcional y borrable. Nunca guardar resultados o secretos
  automáticamente en el historial; explicar su ubicación si se habilita.
- Importación, exportación y respaldos/restauración con formato, destino, progreso,
  cancelación cuando sea posible y resultado real. Sin límites comerciales o
  artificiales de cantidad de respaldos; sí sujetos al disco disponible.
- Roles, permisos, usuarios y mantenimiento cuando el motor y los privilegios de
  la conexión lo permitan. Mensajes accionables cuando no se tenga permiso.
- Tooltips en controles, teclado, foco visible, estados vacíos/carga/error y
  layout compacto. Sin subtítulos decorativos, etiquetas de fase o eslóganes.

## Capacidades por motor
| Área | PostgreSQL | MySQL / MariaDB | SQLite | MongoDB |
|---|---|---|---|---|
| Objetos | Bases, esquemas, tablas y vistas | Bases, tablas y vistas | Archivos, tablas y vistas | Bases, colecciones y vistas compatibles |
| Datos | Filas y tipos PostgreSQL | Filas y tipos MySQL/MariaDB | Filas y afinidades SQLite | Documentos, BSON y campos anidados |
| Consultas | SQL y resultados múltiples | SQL y resultados múltiples | SQL y resultados múltiples | Filtros, operaciones y agregaciones |
| Estructura | Columnas, claves, índices, relaciones | Columnas, claves, índices, relaciones | DDL según versión y restricciones | Índices, validadores y opciones de colección |
| Programación | Funciones, triggers y rutinas compatibles | Triggers, rutinas y eventos compatibles | Triggers; no usuarios de servidor | Pipelines; no rutinas SQL |
| Permisos | Roles y privilegios | Usuarios y privilegios | Permisos del archivo; sin roles SQL | Usuarios y roles según despliegue |
| Transacciones | Según operación y servidor | Según motor de almacenamiento y DDL | Según operación y bloqueo | Según topología y operación |

Esta matriz expresa objetivos. Cada función requiere implementación y pruebas del
adaptador; se mostrará disponible solo cuando funcione con el motor, versión y
permisos concretos. Redis/Valkey figura en el prototipo histórico, pero requiere
confirmar un alcance específico de claves/estructuras antes de prometer soporte.

## Edición y operaciones destructivas
- Las escrituras forman parte del alcance. Puede existir un modo de conexión de
  solo lectura elegido por el usuario; no se impone a todo el módulo.
- Las operaciones visuales usan valores parametrizados e identificadores validados
  y escapados por motor. El editor ejecuta el SQL que el usuario solicita y muestra
  siempre la conexión/base de destino; no se filtra a SELECT por expresiones regulares.
- Antes de borrar registros, truncar o eliminar objetos, se muestra el destino,
  alcance y confirmación adecuada. Operaciones de base completa requieren escribir
  el nombre del objeto. El SQL libre no se anuncia como seguro por un clasificador
  superficial; el editor tiene ejecución explícita y advertencia contextual de destino.
- Ediciones visuales usan clave primaria/identidad y control de concurrencia.
  Un conflicto no sobrescribe silenciosamente datos que cambiaron fuera de Kubo.
  Sin identidad inequívoca se permite inspección y SQL explícito, pero no una
  actualización visual que pueda afectar otra fila por inferencia.
- Guardar muestra los cambios y el resultado real. Descartar solo deshace cambios
  todavía no enviados. No prometer rollback de DDL, importaciones o scripts que el
  motor confirme por separado; distinguir transacciones abiertas de auto-commit.
- MongoDB conserva ObjectId, fechas, binarios y otros tipos BSON mediante una
  representación que permita volver a escribirlos sin convertirlos a texto común.

## Conexiones y protección de datos
- Conexiones locales primero, con datos suministrados explícitamente por el usuario.
  Abrir un archivo SQLite y crear uno nuevo son acciones distintas del selector nativo.
- Conexiones remotas forman parte de la evolución del administrador: TLS con
  validación y, si se incorpora, túnel SSH; no degradar seguridad silenciosamente.
- Perfiles persistentes sin contraseñas en el archivo de configuración. Secretos en
  el almacén seguro del SO cuando esté disponible; si no lo está, usar sesión en
  memoria y avisar que no se guardaron. No usar texto plano como alternativa oculta.
- No leer credenciales de XAMPP/PostgreSQL ni explorar bases del propietario sin
  que elija la conexión. No iniciar servicios ni cambiar archivos de configuración
  del sistema como consecuencia de una operación de cliente.
- Contraseñas y resultados no se registran en logs, Git, telemetría o mensajes de
  error. SQLite seleccionado y exportaciones se limitan a rutas elegidas por el usuario.

## Rendimiento y ciclo de vida
- Paginación y virtualización; no cargar bases/tablas completas para dibujar la UI.
  Evitar conteos completos automáticos; indicar estimaciones como tales.
- Valores largos se previsualizan con truncado explícito y pueden abrirse completos
  mediante una acción acotada. Nunca guardar el texto truncado como si fuera el valor
  original. Importación/exportación usa streaming y progreso para archivos grandes.
- Resultados transportados con límites de memoria/bytes; permitir continuar o
  exportar cuando se alcance el límite. No omitir filas al cambiar de página.
- Consultas con tiempos máximos configurables y cancelación específica por motor.
  Un socket cerrado no prueba que el servidor haya detenido una consulta.
- Conexiones, transacciones y operaciones identificadas en Rust. Invalidar
  respuestas obsoletas al cambiar de objeto o cerrar pestañas. Al cerrar la app,
  avisar de cambios pendientes/transacciones y liberar los recursos propios.
- No modificar procesos externos ni prometer impedir cambios de otros clientes.

## Arquitectura propuesta
React/TypeScript → IPC tipado de Tauri → sesiones y adaptadores Rust.
SQLx es candidato para PostgreSQL, MySQL/MariaDB y SQLite; MongoDB necesita su
propio driver oficial. El selector de archivos usa Diálogo de Tauri. El almacén
seguro y la persistencia de perfiles requieren decisiones de implementación propias.
Se registrará ADR antes de fijar dependencias y contratos. No se instala nada en
esta fase de diseño.

Cada adaptador declara capacidades, operaciones, tipos y errores. El código común
no simula funciones de otro motor ni oculta diferencias transaccionales. Los
respaldos completos pueden necesitar utilidades oficiales compatibles; solo se
mostrarán como disponibles si su proveedor y formato están verificados.

## Orden de implementación propuesto
1. Base de conexiones y espacio de trabajo; vertical PostgreSQL completa para
   exploración, CRUD visual, estructura y editor SQL con pruebas reales.
2. MySQL/MariaDB y SQLite con el mismo flujo y sus diferencias verificadas.
3. MongoDB: documentos, índices, filtros, agregaciones y operaciones BSON.
4. Respaldos/restauración, administración avanzada y conexiones remotas seguras.

El orden divide el trabajo; no reduce el alcance pedido a solo lectura. PostgreSQL
se propone primero por la instalación ya detectada en este Mac. No se usará esa
base para pruebas sin que el propietario introduzca una conexión en la app.

## Aceptación y evidencia
- CRUD, consultas y DDL contra bases aisladas de prueba; verificar cambios en el
  motor y las filas afectadas, no solo mensajes de éxito de la interfaz.
- Paginación, filtros, tipos precisos, Unicode, JSON/BSON, NULL, columnas extensas,
  tablas sin clave primaria y resultados grandes.
- Claves foráneas, errores de validación, concurrencia, permisos insuficientes,
  rollback donde exista, auto-commit y errores parciales en scripts/importaciones.
- Restaurar cada formato exportado o respaldado en una base de prueba aislada y
  comprobar el resultado; no limitarse a verificar que el archivo existe.
- Ausencia de secretos en perfiles/logs, cancelación real por motor y limpieza al
  cerrar. Pruebas de teclado, foco, tooltips y layout en distintos tamaños.
- macOS y Linux: tests, lint, build, pruebas de integración y smoke nativo.
  Fixtures solo en tests; mockups con datos ilustrativos, nunca evidencia de ejecución.

## Mockup
[Mockup v1](../../mockups/kubo-databases-editor-v1.png): propuesta visual de la vista de datos con árbol de conexiones,
editor tabular, cambios pendientes y herramientas de administración. El mockup
no representa bases reales del propietario ni funcionalidad ya implementada.

## Referencias
- Prototipo original: docs/mockups/stackdock.html.
- SQLx: https://docs.rs/sqlx/latest/sqlx/
- Diálogo de Tauri: https://v2.tauri.app/plugin/dialog/
