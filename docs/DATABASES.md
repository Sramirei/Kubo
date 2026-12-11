# Administrador de bases de datos

## Motores locales en 0.3.0-alpha.3

El selector **Motor** abre el espacio propio de PostgreSQL, SQLite, MySQL/MariaDB
o MongoDB. Los motores visitados conservan sus sesiones y borradores al cambiar
la selección. Detectar un servicio no autentica una conexión ni lo inicia.
Estos espacios están incluidos en [0.3.0-alpha.3](https://github.com/Sramirei/Kubo/releases/tag/v0.3.0-alpha.3);
no se promete paridad entre motores ni aceptación completa de cada motor en Windows.

| Motor | Acceso y operaciones | Respaldo |
|---|---|---|
| PostgreSQL | Conexiones locales, esquemas, CRUD, SQL, estructura y restricciones, roles y definiciones | pg_dump/pg_restore custom con herramientas existentes; restaura en base nueva |
| SQLite | Abrir/crear archivo, CRUD tipado, estructura, SQL, perfiles por ruta | Backup API en línea y restauración en archivo nuevo |
| MySQL / MariaDB | Conexiones locales, bases/tablas/vistas, CRUD, SQL y DDL por capacidades | Formato JSONL de Kubo, tablas InnoDB y objetos programables compatibles; base nueva |
| MongoDB | Colecciones, Extended JSON/BSON, CRUD, agregaciones, índices y validadores | BSON de colección/base y JSONL; nuevos destinos |

Guías por motor: [SQLite](SQLITE.md), [MySQL/MariaDB](MYSQL.md),
[MongoDB](MONGODB.md), [respaldos PostgreSQL](POSTGRES_BACKUPS.md).
Pruebas y límites por plataforma en [VALIDATION.md](VALIDATION.md).

## PostgreSQL

Ordenar conserva la comparación nativa del tipo; los tipos sin operador de orden
usan su representación textual con colación C. El filtro busca texto literal,
incluidos `%`, `_` y barra inversa. Los errores del editor incluyen SQLSTATE y
posición original cuando el servidor la aporta; solo se muestra el mensaje
estructural permitido, omitiendo fragmentos citados, credenciales, DETAIL/HINT y
mensajes arbitrarios de funciones. Tras un error o interrupción, el conteo de
filas es **no confirmado**: no implica cero escrituras ni rollback de COMMIT previos.
Tras reiniciar PostgreSQL, Actualizar guía a desconectar/reconectar; no se reenvían
consultas automáticamente. Véase [aceptación nativa](PRUEBAS_ACEPTACION.md).

El espacio PostgreSQL permite:
- Guardar conexiones con contraseña en el almacén seguro del sistema, conectar automáticamente y desconectar/eliminar sin borrar la base.
- Explorar bases del servidor → esquemas (incluidos vacíos) → tablas/vistas; buscar por nombre o esquema y abrir menús con clic derecho.
- Ver columnas, tipos, nulabilidad, valores predeterminados y claves primarias.
- Consultar filas con filtro, ordenación y paginación sin cargar toda la tabla.
- Insertar, editar, duplicar y borrar registros; selección de fila, acciones con texto, doble clic y menú contextual.
- Exportar tablas/vistas completas a CSV e importar CSV en tablas existentes con vista previa y transacción atómica.
- Renombrar, vaciar o eliminar tablas/vistas con confirmación; sin CASCADE.
- Renombrar o eliminar bases de usuario desde su resumen → Operaciones, con confirmación por nombre.
- Ejecutar SQL seleccionado o scripts, ver varios resultados, cancelar y controlar
  transacciones con COMMIT/ROLLBACK en el editor.
- Preparar CREATE TABLE y ALTER TABLE desde acciones de estructura para
  revisarlos y ejecutarlos en SQL. El editor permite otras operaciones que el
  usuario PostgreSQL tenga autorizadas; no se limita a SELECT.

También permite crear/reemplazar PK y UNIQUE compuestas, CHECK con operadores
cerrados y claves foráneas compuestas; renombrar, validar y eliminar restricciones
propias. Las relaciones entrantes se administran en su tabla de origen. El DDL de
restricciones usa ONLY y RESTRICT, y se revierte si PostgreSQL rechaza el cambio.
Las confirmaciones delimitan los nombres que contienen puntos o comillas.

**Respaldos** guarda y restaura con progreso real por fases/bytes y cancelación.
**Administración** muestra roles y permisos, definiciones reales de vistas,
funciones, procedimientos y triggers y un diagrama navegable de relaciones.
Las definiciones se abren en SQL para revisión antes de ejecutar. Los roles son
globales al servidor: crear añade un rol NOLOGIN sin atributos elevados; el usuario
puede gestionar login, membresías, permisos de tabla, renombrar y eliminar con
confirmación. No se ejecuta DROP OWNED ni CASCADE automáticamente.

Los editores ofrecen favoritos de texto guardados explícitamente e historial
opcional/borrable de metadatos de ejecución. El historial no guarda SQL, documentos,
resultados, credenciales ni nombres de bases. No se anuncian paridad total con
phpMyAdmin ni conexiones remotas: cada guía distingue formularios, SQL explícito y
restricciones del motor. El mockup permanece como referencia visual.

## Conectar
1. Abre Kubo y entra en Bases de datos → Nueva conexión.
2. Introduce un nombre, host local (localhost, 127.0.0.1 o ::1), puerto, base,
   usuario y contraseña de una instalación PostgreSQL que ya esté funcionando.
3. Pulsa Conectar. Kubo autentica y lista solo los objetos accesibles a ese usuario.
4. Selecciona una tabla para cargar Datos o Estructura. SQL funciona también sin
   seleccionar tabla. «Buscar tablas» en Conexiones filtra nombres y esquemas, sin cambiar los datos de la tabla abierta.

Detectar PostgreSQL no crea una conexión ni inicia el servidor. El puerto predeterminado es 5432.
`localhost`, `local host` y `127.0.0.1` apuntan al loopback IPv4; `::1` usa IPv6.
Los hosts remotos todavía se rechazan; el conector actual usa NoTLS solamente en loopback.
El selector de motor permite cambiar al espacio de SQLite, MySQL/MariaDB o MongoDB sin convertir sus conexiones en PostgreSQL.

«Guardar conexión» guarda la contraseña en Keychain de macOS, Secret Service en
Linux o Windows Credential Manager y activa la conexión automática al iniciar. El secreto nunca se devuelve a
JavaScript ni se muestra al editar: el campo de contraseña comienza vacío y permite
reemplazarla. Nombre, host, puerto, base y usuario se guardan en `connections.json`
dentro del directorio de configuración Tauri de `dev.kubo.desktop`; la contraseña
no está en ese JSON, localStorage, argumentos de procesos ni logs.

Los perfiles antiguos necesitan introducir la contraseña una vez en Editar conexión
para activar esta función, porque antes no se guardaba. «Solo esta sesión» permite
conectar sin persistir la nueva credencial. Desbloquea o permite el acceso al llavero
si el SO lo solicita. Si el almacén falla, Kubo avisa y no usa texto plano como
alternativa; la sesión autenticada puede seguir funcionando.

La restauración automática es secuencial e idempotente, con el límite de cinco
sesiones. Un servidor inaccesible o un llavero bloqueado produce un error por perfil
y reintento explícito; no hay un bucle de intentos. PostgreSQL conserva los datos;
la configuración de conexión no es un respaldo. Ver [ADR 0006](adr/0006-secure-automatic-connections.md).

Desconectar conserva el perfil. El menú ⋯ → Eliminar conexión cierra la sesión y
elimina su perfil guardado y su credencial del almacén seguro. Cerrar Kubo libera las conexiones y conserva los perfiles;
las escrituras ya confirmadas siguen en PostgreSQL, las transacciones pendientes
se revierten y los borradores SQL/ediciones sin guardar no persisten.

## Estructura visual
Estructura muestra columnas, índices, restricciones y claves foráneas entrantes y
salientes. Permite añadir/renombrar/eliminar columnas y crear/eliminar índices B-tree
simples o compuestos, opcionalmente únicos. Los índices ligados a restricciones se
administran desde SQL. Borrar una columna requiere escribir su nombre completo y
puede eliminar los índices y restricciones propios de esa columna; las dependencias
externas se protegen con RESTRICT. No se usa CASCADE.

Cada columna ofrece **Exigir valor** (SET NOT NULL) o **Permitir NULL** (DROP NOT
NULL). Se confirma escribiendo `esquema.tabla.columna`; PostgreSQL valida los datos
existentes sin rellenar ni eliminar nulos. Si hay NULL al exigir valor, faltan
permisos o existen restricciones incompatibles, la transacción se revierte y se
muestra el error. PK e IDENTITY no permiten esta acción. La alteración puede tomar
un bloqueo exclusivo, recorrer la tabla y afectar tablas heredadas. El cambio se
confirma aparte de la transacción del editor SQL; la acción de NULL no cambia tipos ni defaults.

**Editar tipo y default** abre un formulario por columna. El tipo nuevo se elige
explícitamente de la lista existente, con longitud de varchar y precisión/escala
numeric validadas. Se muestra el tipo actual; no se preselecciona otro en silencio.
La confirmación exige `esquema.tabla.columna` y explica bloqueos, reescritura y
posible redondeo/pérdida de precisión según la conversión de PostgreSQL. Se usa la
conversión implícita/de asignación del motor, sin USING ni CASCADE. Un default
incompatible o una vista dependiente puede impedir el cambio; no se elimina para
forzarlo. Las conversiones personalizadas se realizan desde SQL.

El predeterminado admite un literal, NULL, CURRENT_DATE, CURRENT_TIMESTAMP o quitar
el default. El literal se escribe sin comillas SQL, conserva vacío y texto NULL,
y se limita a 8192 bytes UTF-8 sin NUL. Las expresiones existentes se muestran pero
no se interpretan como un literal editable. El nuevo default solo afecta a futuras
escrituras que lo usen; no reemplaza datos anteriores. NULL no elimina NOT NULL y
puede provocar rechazo de nuevas inserciones. Tipo y default se confirman como
operaciones separadas; no son una edición atómica conjunta. IDENTITY y columnas
generadas se protegen tanto en UI como bajo bloqueo en Rust y se administran desde
SQL en este incremento. PostgreSQL decide compatibilidad y permisos efectivos.

«Nueva tabla» abre el asistente visual de tablas y esquemas. Elige el esquema destino,
columnas y tipos; permite una PK e identificadores IDENTITY enteros. Las definiciones
avanzadas se realizan con SQL. Solo se modifican tablas ordinarias con permisos
reales de propietario. [Comparación y pendientes de phpMyAdmin](PHPMYADMIN_PARITY.md).

## Editar datos
El icono de lápiz abre el inspector. Modifica campos y pulsa Guardar cambios.
El formulario usa campos de valor y un selector por columna, sin checkboxes:
- Valor: envía exactamente el contenido, incluido el texto vacío.
- NULL · sin valor: envía NULL; disponible en columnas que lo permiten.
- Predeterminado: al insertar omite la columna para que PostgreSQL aplique su default.

Los identificadores automáticos se dejan en Predeterminado; las columnas generadas
se omiten y no se editan. Duplicar no copia la clave primaria, pero conserva los
otros valores aunque la columna tenga un default. Editar envía solo los cambios;
NULL y texto vacío nunca se confunden.

Las ediciones/borrados visuales requieren clave primaria y se identifican mediante
la tabla física, ubicación y versión PostgreSQL (`tableoid`, `ctid`, `xmin`). Si
otra conexión cambia el registro, se rechaza el guardado y se pide actualizar.
No se sobrescribe una versión posterior. Tablas sin PK y vistas se pueden leer;
para una escritura explícita usa SQL con sus reglas y permisos.

La vista previa limita valores largos. No se permite guardar como original un
registro con valores truncados desde el editor visual. Consulta o modifica esa
columna desde SQL de forma explícita. En producción utiliza un usuario con los
permisos que realmente necesites; el usuario de conexión determina el acceso.

## SQL y transacciones
⌘/Ctrl+Enter ejecuta la selección, o el contenido si no hay selección. El destino
siempre está visible. El editor conserva el borrador separado por conexión.
Las escrituras SQL son reales y pueden modificar o eliminar datos. La vista de
estructura prepara sentencias para revisión; no las ejecuta automáticamente.

El editor usa una conexión distinta de las operaciones visuales. Una transacción
abierta en SQL no incluye los guardados desde Datos. COMMIT confirma esa
transacción; ROLLBACK deshace sus cambios todavía sin confirmar. Un error o cancelar
un script no garantiza deshacer sentencias que ya hayan confirmado cambios.

El límite de ejecución se ajusta entre 1 y 600 segundos (30 por defecto). Cancelar
se asocia a la ejecución concreta y sincroniza el cierre de esa operación antes
de permitir la siguiente. Si no puede comprobarse la disponibilidad, se informa
de la incertidumbre y puede cerrarse la sesión. Cancelar no equivale a rollback.

## Límites actuales
- Cinco sesiones, cada una con una conexión de navegación y otra de SQL.
- Listado de hasta 2000 tablas/vistas; se informa del exceso sin ocultarlo.
- Hasta 200 columnas en el visor; páginas de hasta 100 filas (cinco si hay más de
  40 columnas), y 1 MiB retenido por página. La continuación usa las filas devueltas.
- Editor SQL: 256 KiB de texto; hasta 500 filas, 100 resultados y 1 MiB de datos
  retenidos por ejecución. Un valor individual del protocolo puede recibirse antes
  de detectar ese límite; no se promete memoria máxima absoluta para SQL arbitrario.
- Filas visuales ordenadas con clave completa y desempate físico; vistas con
  desempate de su representación. Cambios externos o vistas volátiles pueden
  alterar páginas entre consultas: no se mantiene una instantánea transaccional.
- La confirmación de cierre cubre la ventana nativa. Salidas forzadas o terminación
  del proceso no pueden ofrecer un diálogo; PostgreSQL libera esas conexiones.

## Validación y contribuciones
`npm run test:database` usa únicamente un cluster temporal creado por el script,
con puerto loopback aleatorio y datos de prueba. Lo detiene y elimina al terminar.
`node scripts/test-postgres.mjs --ui` ofrece la misma fixture para QA manual hasta
Ctrl+C. Nunca uses credenciales personales en tests, capturas públicas o CI.

El ejecutable acepta `--check-database`: recibe ConnectionInput como JSON por stdin,
autentica, cuenta objetos y desconecta. No acepta contraseñas en argumentos ni las
imprime. Esta comprobación del núcleo no demuestra por sí sola un recorrido de UI.
Ver [validación](VALIDATION.md), [ADR 0003](adr/0003-database-workspace.md) y
[desarrollo](DEVELOPMENT.md).

## Conexiones, árbol y menús
Cada conexión tiene un botón de tres puntos y menú con clic derecho. «Eliminar
conexión» cierra sus sesiones y la quita de Kubo: no elimina bases, tablas ni datos.
También puede quitarse una conexión distinta de la seleccionada. Si tiene una
transacción SQL abierta, se advierte que se revertirá al desconectar.
La flecha junto al nombre de la base pliega/despliega su lista de tablas sin
cambiar la tabla que estás viendo.

El botón de acciones de cada tabla o el clic derecho abre Datos, Estructura,
consulta SELECT, Insertar, Importar, Exportar y Operaciones. El mismo menú está
junto a la tabla seleccionada. Con teclado: Tab hasta el botón, Enter para abrir,
flechas/Home/End para moverse y Escape para cerrar devolviendo el foco.

## Acciones sobre registros
Selecciona una fila con su control o un clic. Los botones Editar seleccionado,
Duplicar seleccionado y Eliminar seleccionado indican el destino. Cada fila tiene
Editar y un menú para duplicar/eliminar; el doble clic abre el inspector. Las
acciones incompatibles quedan deshabilitadas y conservan su explicación.
Insertar abre su formulario en la barra superior. Los identificadores BY DEFAULT
AS IDENTITY se omiten inicialmente para que PostgreSQL los genere; se puede optar
por enviar un valor explícito cuando el motor lo permita.

## Importar y exportar CSV
Exportar guarda todos los registros completos, no solo la página/filtro visibles,
en CSV UTF-8 con encabezados. El destino se elige en un diálogo nativo. Se escribe
por bloques a un temporal `.kubo-export-*` y se publica al terminar; un error normal
no reemplaza el archivo anterior con una copia parcial. No incluye estructura,
usuarios, roles, secuencias o respaldos completos.

Importar permite elegir un CSV UTF-8 de hasta 8 MiB, 100000 filas y 200 columnas.
Se validan cabeceras, comillas, límites y columnas, y se muestran hasta cinco filas
abreviadas para revisión. Confirmar inserta en la tabla existente sin vaciarla.
Un error de restricción, formato o COPY revierte toda esa importación. Columnas
omitidas usan sus valores predeterminados; no se importan columnas generadas.
No se reajustan secuencias automáticamente al importar claves explícitas.

El marcador `\N` sin comillas representa NULL. `""` es texto vacío y `"\N"` es el
texto literal \N. Los datos exportados conservan esas diferencias, los saltos,
comillas y la precisión textual de PostgreSQL. La vista previa es textual; COPY
respeta las comillas del archivo al interpretar NULL. CSV no equivale a backup.

En Linux el selector usa XDG Desktop Portal y necesita una sesión de escritorio y
su backend de archivos (GNOME/KDE/GTK). Los paquetes DEB/RPM declaran el portal;
AppImage depende del portal del escritorio anfitrión. No se concede acceso general
al filesystem ni al diálogo desde JavaScript: el guardado lo solicita Rust.
Configuración de dependencias: https://v2.tauri.app/reference/config/#debconfig.

## Operaciones
Renombrar valida un solo nombre de objeto y mantiene el esquema. Vaciar usa
TRUNCATE CONTINUE IDENTITY RESTRICT, incluye descendientes/particiones cuando
existen y no reinicia secuencias. Eliminar usa DROP RESTRICT: las dependencias
impiden borrar el objeto. Vistas no admiten TRUNCATE desde este formulario.
Vaciar/eliminar requieren escribir el nombre completo `esquema.objeto`.
Se confirman aparte de las transacciones abiertas en SQL. Durante estas acciones
no se puede iniciar SQL ni cambiar el destino; un fallo al actualizar el catálogo
después no se presenta como si una operación ya confirmada se hubiera revertido.


## Bases de datos y esquemas
El árbol muestra las bases no plantilla del servidor. Las que no permiten CONNECT
al usuario se muestran deshabilitadas. Al abrir otra base se autentica con las
credenciales de la sesión mantenidas únicamente en memoria. Solo después de conectar
se cierra la sesión anterior; si falla, se conserva la vista anterior. Se confirma
el descarte de SQL/transacciones pendientes. Si había perfil guardado, se actualiza
su base seleccionada. Con cinco sesiones abiertas puede ser necesario desconectar
una antes de cambiar de base (el cambio necesita una plaza temporal).

Cada base despliega sus esquemas con permiso USAGE, incluidos los vacíos; no se
muestran esquemas de sistema. Los nombres schema.tabla siguen visibles en la ruta,
los tooltips y el nombre accesible de los botones. La búsqueda superior y la del
árbol se aplican conjuntamente.

Pulsa el nombre de la base en la ruta superior para volver a su resumen. El menú ⋯
o clic derecho de su nodo permite abrir Resumen u Operaciones. En el resumen se
pueden preparar CREATE DATABASE y CREATE SCHEMA para revisión en SQL.
Operaciones permite renombrar o eliminar la base seleccionada. Ambas requieren
escribir el nombre actual; eliminar destruye todos sus esquemas y datos.

Kubo abre una conexión de mantenimiento a `postgres`, comprueba existencia/propiedad
y el nombre destino, y cierra únicamente sus sesiones de la base afectada. Las
credenciales deben poder conectar a `postgres`. No termina conexiones de otras
aplicaciones ni usa DROP FORCE. Si PostgreSQL rechaza la acción por sesiones externas,
se informa de que las sesiones propias ya se cerraron y se permite reconectar.
No se reabre automáticamente la sesión cerrada: se actualiza el perfil y se
solicita reconexión. PostgreSQL aplica los permisos reales. Las bases `postgres`,
`template0` y `template1` están protegidas en estos controles.

## Biblioteca y cierre

Los favoritos se guardan manualmente en `query-library.json` dentro de la
configuración local de Kubo. Revisa el texto antes de guardarlo para no incluir
secretos. El historial está desactivado por defecto y conserva hasta 500 entradas
de fecha, motor, duración y resultado, nunca el contenido de la consulta.

Un único coordinador de cierre consulta a los espacios de trabajo antes de cerrar
la ventana. Si hay operaciones, ediciones o transacciones pendientes pide confirmar,
solicita cancelación, espera la limpieza propia y desconecta. Un error de cierre
mantiene la ventana abierta. Las escrituras ya confirmadas no se deshacen; terminar
el proceso desde el SO no garantiza ejecutar esta limpieza.
