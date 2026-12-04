# SQLite en Kubo

En **Bases de datos**, elige **SQLite**. **Abrir archivo** selecciona una base
local existente. Puedes marcar **Solo lectura al abrir** antes de elegirla.
**Crear archivo** inicializa una base en una ruta nueva. El perfil opcional
guarda la ruta y el modo de apertura en `sqlite-profiles.json` dentro de la
configuración de la aplicación. Quitar un perfil conserva el archivo SQLite.

La aplicación incorpora SQLite mediante rusqlite. Las conexiones permanecen
independientes al cambiar de archivo o motor y cada archivo conserva su
borrador SQL en memoria durante la sesión de Kubo.

## Datos y estructura

- El catálogo incluye tablas ordinarias, tablas virtuales y vistas del esquema
  principal. **Estructura** muestra columnas, valores predeterminados, claves
  primarias, índices, claves foráneas, triggers y la definición SQL.
- **Datos** permite buscar subcadenas, ordenar columnas y recorrer páginas
  de 25 filas. El límite por página puede reducir la cantidad mostrada para
  valores grandes. El botón **Actualizar** vuelve a consultar el archivo.
- En tablas ordinarias puedes crear y duplicar registros. Editar o eliminar un
  registro requiere una clave primaria completa. La operación verifica la
  versión del esquema y compara la fila original dentro de una transacción
  de escritura. Si cambió desde que se leyó, actualiza la página antes de
  intentarlo de nuevo. Una tabla sin clave primaria sigue admitiendo altas y SQL.
- Los valores mantienen su clase SQLite. Los enteros de 64 bits se transportan
  como decimales, los reales como texto de ida y vuelta, los BLOB y textos
  con bytes no UTF-8 como hexadecimal. NULL y texto vacío se distinguen.
  La afinidad de columna puede ajustar el tipo almacenado al escribir.
- Los formularios de estructura generan SQL para crear tablas, vistas e índices,
  renombrar tablas o columnas, añadir o eliminar columnas y eliminar objetos,
  índices o triggers. Se muestra el SQL y la ruta para confirmar. SQLite valida
  dependencias y aplica cada cambio en una transacción. Para otros cambios
  compatibles, como crear triggers o reconstruir una tabla para modificar
  una restricción, usa el editor SQL.

## SQL

Selecciona **SQL** para ejecutar el script o el fragmento seleccionado.
`Cmd+Enter` o `Ctrl+Enter` ejecuta la selección o el script completo si
no hay una selección. En modo de escritura se confirma la ruta antes de
enviar el script. La interfaz presenta cada resultado, duración y cambios
observados por SQLite, incluidas las escrituras de triggers y cascadas.

Kubo gestiona la transacción completa. Si falla una sentencia, se cancela o
se agota el tiempo configurado, SQLite revierte los cambios del script.
El tiempo máximo configurable es de 1 a 120 segundos y **Cancelar consulta**
interrumpe el motor, además de cancelar un script que aún espera su turno.
Los scripts admiten hasta 40 sentencias y 256 KiB de SQL. Las vistas de datos y
consultas admiten celdas de hasta 1 MiB y hasta 2 MiB de valores serializados.
Los resultados SQL muestran hasta 200 filas por sentencia e indican cuándo
la vista es parcial. Usa una proyección, filtros o `substr()` para acotar
resultados grandes.

Se mantienen las claves foráneas activas. El editor permite las consultas
PRAGMA de metadatos compatibles y restringe el acceso a archivos fuera del
seleccionado, las extensiones externas, los cambios de configuración PRAGMA
y el control explícito de transacciones. Devuelve el número de sentencia en
los errores de ejecución sin copiar el SQL ni los valores en el mensaje.

## CSV, respaldo y restauración

- **Exportar CSV tipado** selecciona una ruta nueva. El encabezado contiene los
  nombres de columnas y los valores son JSON tipado en campos CSV estándar.
  Por ejemplo, `{"kind":"null"}` representa NULL y
  `{"kind":"integer","value":"9223372036854775807"}` representa un entero
  exacto. Se exportan los campos escribibles de tablas ordinarias y los campos
  visibles de vistas y tablas virtuales. La exportación recorre una instantánea.
- **Importar CSV** confirma la tabla de destino y permite seleccionar CSV
  tipado o CSV de texto UTF-8. La primera fila debe identificar campos
  escribibles mediante encabezados únicos. Las columnas omitidas usan los
  predeterminados de la tabla. En CSV de texto cada campo se vincula como
  texto, incluido el vacío, y SQLite aplica su afinidad. Una fila inválida
  revierte toda la importación. El tamaño máximo de entrada es 64 MiB.
- **Guardar respaldo** usa la API de respaldo en línea de SQLite, que incluye
  transacciones confirmadas en WAL. Kubo verifica la integridad de la copia
  y la publica como un archivo independiente. **Restaurar en archivo nuevo**
  solicita el respaldo y después el destino. Kubo copia y verifica la base de
  origen antes de abrir el destino. Ninguna de estas operaciones sustituye
  archivos existentes.
- CSV y copias muestran que la operación está en curso y reportan el volumen
  al completarse. **Cancelar operación** o **Cancelar restauración** detiene
  la lectura entre filas o pasos de copia y durante trabajo del motor que se
  puede interrumpir. Una cancelación aceptada antes de confirmar revierte la
  importación o elimina el archivo temporal. La confirmación irrevocable de
  SQLite y la publicación se completan si ya comenzaron. Los respaldos y la
  verificación usan un límite de 5 minutos.

Kubo valida el archivo seleccionado y su identidad al reutilizar la sesión.
Los destinos requieren un archivo nuevo en una carpeta existente. SQLite
gestiona sus archivos auxiliares y los permisos del sistema de archivos.
Kubo rechaza enlaces simbólicos y enlaces físicos para el archivo y
auxiliares conocidos. Los archivos existentes de cero bytes requieren
inicialización mediante **Crear archivo** en un destino nuevo.

## Verificación

Las pruebas Rust usan archivos temporales y el motor incorporado. Cubren
precisión de valores, conflictos de actualización, rollback de SQL y CSV,
cancelación, timeout, validación de rutas y restauración de un respaldo con
WAL activo. Las pruebas React comprueban el destino, la confirmación, el envío
de tipos, los cambios de archivo y las respuestas tardías con un cliente
inyectable. Ver la evidencia general de plataformas en
[VALIDATION.md](VALIDATION.md).
