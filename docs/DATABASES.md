# Administrador de bases de datos

## Disponible en código fuente
La primera vertical funciona con PostgreSQL local. Bases de datos permite:
- Crear y quitar conexiones de sesión sin borrar la base; árbol plegable y acciones de conexión.
- Listar tablas/vistas y abrir su menú con clic derecho o el botón de acciones.
- Ver columnas, tipos, nulabilidad, valores predeterminados y claves primarias.
- Consultar filas con filtro, ordenación y paginación sin cargar toda la tabla.
- Insertar, editar, duplicar y borrar registros; selección de fila, acciones con texto, doble clic y menú contextual.
- Exportar tablas/vistas completas a CSV e importar CSV en tablas existentes con vista previa y transacción atómica.
- Renombrar, vaciar o eliminar tablas/vistas con confirmación; sin CASCADE.
- Ejecutar SQL seleccionado o scripts, ver varios resultados, cancelar y controlar
  transacciones con COMMIT/ROLLBACK en el editor.
- Preparar CREATE TABLE y ALTER TABLE desde acciones de estructura para
  revisarlos y ejecutarlos en SQL. El editor permite otras operaciones que el
  usuario PostgreSQL tenga autorizadas; no se limita a SELECT.

MySQL/MariaDB, SQLite, MongoDB, relaciones/índices con editores visuales dedicados,
backups/restauración, perfiles persistentes y conexiones
remotas siguen siendo entregas pendientes. No hay controles que los simulen.
El mockup es la dirección visual del administrador completo, no una certificación
de cada pestaña o motor en esta vertical.

## Conectar
1. Inicia `npm run desktop` desde la raíz y abre Bases de datos → Nueva conexión.
2. Introduce un nombre, host local (localhost, 127.0.0.1 o ::1), puerto, base,
   usuario y contraseña de una instalación PostgreSQL que ya esté funcionando.
3. Pulsa Conectar. Kubo autentica y lista solo los objetos accesibles a ese usuario.
4. Selecciona una tabla para cargar Datos o Estructura. SQL funciona también sin
   seleccionar tabla. La búsqueda superior filtra nombres de objetos.

Detectar PostgreSQL no crea una conexión ni inicia el servidor. La contraseña no
se guarda y las conexiones duran esta sesión. Al desconectar o cerrar Kubo hay que
introducir las credenciales otra vez. El puerto predeterminado es 5432.

## Editar datos
El icono de lápiz abre el inspector. Modifica campos y pulsa Guardar cambios.
NULL y texto vacío son diferentes. En registros nuevos, «Enviar valor» decide si
la columna se envía; las omitidas usan sus valores predeterminados o las reglas
del motor. Las columnas generadas se omiten. Duplicar no copia la clave primaria.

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
