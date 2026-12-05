# MySQL y MariaDB

En **Bases de datos → MySQL / MariaDB**, abre una conexión local a un servidor activo. Usa `localhost`, `127.0.0.1` o `::1` y el puerto y usuario del servidor. La base inicial es opcional. Kubo informa el producto y versión que devuelve el servidor. Un perfil guardado contiene los datos de conexión y usa Keychain o Secret Service para la contraseña. Guardar es opcional y los perfiles se conectan al seleccionarlos.

Kubo realiza las consultas mediante el protocolo nativo de ambos motores. Conectarse no arranca ni modifica el servicio. El adaptador trabaja por TCP de loopback y no ofrece conexiones remotas.

## Datos y estructura

El explorador lista bases, tablas y vistas visibles al usuario de conexión. Muestra tipos, valores predeterminados, claves primarias, índices y restricciones, incluidas las claves foráneas y sus reglas. La búsqueda general filtra el catálogo. En la tabla se puede ordenar y filtrar por una columna, ajustar dicho filtro a NULL y avanzar por páginas de hasta 50 filas. Las tablas sin clave primaria se pueden consultar e insertar si usan InnoDB. Su orden puede cambiar entre páginas.

La edición o eliminación visual usa la clave primaria, incluso si es compuesta, bloquea la fila en una transacción InnoDB y compara su contenido con el que se mostró inicialmente. Cuando otra sesión cambió o eliminó esa fila, Kubo pide actualizar. La eliminación exige confirmar la tabla y muestra el valor de su clave. Los campos cortos se pueden inspeccionar desde la fila. Los valores largos se marcan como parciales y esas filas quedan fuera de la edición visual. Los enteros, decimales, temporales y binarios se muestran como texto exacto o hexadecimal, evitando una conversión a número JavaScript. En las operaciones visuales, `TIMESTAMP` se lee y escribe en UTC con la sesión de Kubo.

Las operaciones de estructura permiten crear o eliminar bases de usuario, crear, renombrar, vaciar o eliminar tablas, añadir o eliminar columnas y crear o eliminar índices de una columna. La creación visual de tabla proporciona una clave `id BIGINT UNSIGNED AUTO_INCREMENT`. Para definiciones avanzadas usa el editor SQL. El motor puede confirmar el DDL implícitamente. [Confirmaciones implícitas en MySQL](https://dev.mysql.com/doc/refman/8.4/en/implicit-commit.html).

## SQL

El editor ejecuta la selección o el contenido completo mediante **Ejecutar SQL** o **⌘/Ctrl+Enter**. Cada base conserva su borrador mientras está abierta la conexión. Cada ejecución SQL usa su propia sesión, admite varios resultados e informa errores, duración y filas afectadas. Escribe `BEGIN` y `COMMIT` en el mismo script si necesitas una transacción explícita. Los scripts pueden dejar cambios confirmados aunque una sentencia posterior falle. La vistas de resultados se limitan a 30 conjuntos, 1.000 filas y aproximadamente 4 MiB por ejecución.

Puedes fijar entre 1 y 120 segundos de ejecución. Al cancelar, Kubo solicita cerrar la conexión SQL específica y comprueba si dejó de aparecer en el servidor. Si no puede confirmar la detención, lo indica. Las escrituras ya confirmadas pueden seguir presentes. [KILL en MariaDB](https://mariadb.com/docs/server/reference/sql-statements/administrative-sql-statements/kill).

## CSV

**Exportar CSV** guarda columnas escribibles de la tabla y sus filas con encabezados. **Importar CSV** añade filas a una tabla InnoDB en una transacción. Cada encabezado debe ser una columna escribible y aparecer una sola vez. El formato conserva NULL como `\N`, binarios como `\x` seguido de sus bytes hexadecimales y un texto que empiece por barra inversa con una barra adicional. Las columnas generadas por el motor quedan fuera de la transferencia CSV.

Kubo selecciona las rutas mediante el diálogo del sistema. La exportación se publica de forma atómica en un nombre nuevo. El usuario de conexión necesita permisos de lectura para exportar y de inserción para importar.

## Archivos `.sql`

**Exportar .sql** escribe la base seleccionada desde una instantánea consistente:
definiciones de tablas, filas en `INSERT` por lotes (binarios y `BIT` sin pérdida),
funciones, procedimientos, vistas, triggers y eventos, sin cláusulas `DEFINER`.
No incluye cuentas ni privilegios. Los objetos que no sean tablas o vistas, como
secuencias, detienen la exportación con un mensaje.

**Importar .sql** ejecuta el archivo en la base elegida, sentencia por sentencia,
y pide escribir el nombre de la base para confirmar. Reconoce comillas,
comentarios, comentarios ejecutables y `DELIMITER`, y acepta volcados de
`mariadb-dump`. Se detiene en el primer error e informa la línea y cuántas
sentencias se aplicaron: **no es transaccional** y lo aplicado permanece. Un
volcado puede contener cualquier SQL permitido a tu usuario; importa solo archivos
de confianza. Los objetos con `DEFINER` de otra cuenta requieren privilegios de
administración. Cada sentencia admite hasta 64 MiB.

## Usuarios y servidor

La pestaña **Usuarios y servidor** lista las cuentas, muestra sus privilegios sin
hashes de contraseña, crea cuentas, cambia contraseñas, concede privilegios por
base (con perfiles predefinidos), los revoca y elimina cuentas. Cada cambio exige
escribir `usuario@equipo`. Las cuentas internas del servidor y la cuenta de la
conexión actual están protegidas. Se necesitan los privilegios correspondientes.
Los privilegios globales, por tabla o columna, y los roles se gestionan con SQL.

**Procesos y variables** muestra la lista de procesos, las variables y el estado
global, y permite terminar un proceso confirmando su identificador.

## Respaldo y restauración

**Respaldar base** genera un archivo JSONL de Kubo para bases visibles de usuario con tablas InnoDB. El respaldo transmite las filas tipadas de una instantánea de InnoDB y guarda las definiciones de tablas y objetos programables visibles. Evita cambios de estructura mientras se genera una copia. El archivo conserva columnas, índices, restricciones internas, vistas, funciones, procedimientos, triggers y eventos que cumplan las restricciones de restauración. [Instantáneas de transacción en MariaDB](https://mariadb.com/docs/server/ha-and-performance/standard-replication/enhancements-for-start-transaction-with-consistent-snapshot).

**Restaurar respaldo** requiere escribir una base nueva con su confirmación. Kubo crea las tablas, restaura y verifica las relaciones de las filas, y después crea los objetos programables. Las vistas se reconstruyen en el orden que permiten sus dependencias y los triggers se crean tras cargar los datos. El definidor pasa a ser el usuario que restaura y los eventos se crean deshabilitados. Si falla después de la creación, la base nueva puede contener tablas, datos u objetos creados hasta entonces. Revisa su estado antes de volver a intentar. Selecciona exclusivamente un respaldo de confianza porque puede contener código SQL que se almacenará en el motor.

El formato admite bases con tablas InnoDB, opciones de tabla compatibles, objetos accesibles con los permisos de la conexión y referencias calificadas a la misma base cuando se pueden relocalizar con seguridad. Los objetos con SQL dinámico, acciones administrativas, acceso a archivos, sintaxis ambigua o referencias calificadas externas detectadas requieren restauración manual. Kubo informa el error del objeto en lugar de omitirlo. Las cuentas del servidor, sus permisos, configuraciones globales y motores de almacenamiento alternativos quedan fuera del respaldo de base. Un cambio entre versiones o productos puede requerir ajustar definiciones o cotejamientos. Algunas características de MariaDB y MySQL difieren.

Las transferencias de archivos se hacen en segundo plano. El tamaño total de copia depende del espacio en disco. El archivo utiliza un máximo de 64 MiB por registro, incluido su encabezado de metadatos. La interfaz informa que la transferencia sigue activa y el número de filas al finalizar.

## Verificación

`node scripts/test-mysql.mjs` crea y elimina una instancia MariaDB desechable. Incluye ida y vuelta de volcados `.sql` comparada con `CHECKSUM`, importación de un volcado de `mariadb-dump` y gestión de cuentas (MariaDB 10.11.14 en Ubuntu 24.04, 2026-12-05). Usa la instalación existente de XAMPP en macOS o un directorio indicado con `KUBO_MARIADB_BASE`. El script inicializa un directorio privado y usa un puerto loopback aleatorio. Las pruebas validan MariaDB 10.4.28 en macOS. MySQL de Oracle, Linux y otros lanzamientos quedan pendientes de una ejecución real. `npx vitest run src/features/databases/mysql/MysqlWorkspace.test.tsx` prueba los flujos visuales con un cliente inyectado.
