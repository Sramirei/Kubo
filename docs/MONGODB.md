# Administrar MongoDB local con Kubo

En **Bases de datos → MongoDB → Nueva conexión MongoDB**, indica el puerto de un servidor que ya esté en ejecución. Kubo admite `localhost` (IPv4), direcciones `127.x.x.x` y `::1`. Si el servidor exige autenticación, especifica el usuario, la contraseña y la base donde se creó el usuario. La conexión se comprueba con el driver oficial antes de abrir el catálogo.

**Guardar perfil** es opcional. `mongo-connections.json` reúne el host, el puerto, el usuario y la base de autenticación. Las contraseñas de perfiles autenticados se guardan en Keychain de macOS o Secret Service de Linux bajo `kubo.mongo`. Si el almacén seguro está bloqueado o no está disponible, puedes seguir usando la conexión en memoria. Puedes reconectar o eliminar el perfil desde **Perfiles MongoDB guardados**.

## Documentos y estructura

- En **Documentos**, usa filtro, proyección y orden en Extended JSON. Por ejemplo, `{"activo":true}`, `{"nombre":1}` y `{"nombre":1}` respectivamente. El orden de `find` añade `_id` como desempate cuando aplica. Las páginas consultan los datos de nuevo, por lo que las escrituras simultáneas pueden desplazar posiciones.
- Los resultados conservan tipos BSON con Extended JSON canónico. Las fechas usan `$date`, ObjectId usa `$oid`, los datos binarios usan `$binary` y los enteros de 64 bits usan `$numberLong` con el valor como texto. [MongoDB Extended JSON](https://www.mongodb.com/docs/manual/reference/mongodb-extended-json/)
- Puedes crear, duplicar, editar y eliminar documentos compatibles. El reemplazo y el borrado exigen el `_id` y el documento original completo. MongoDB comprueba ambos en la misma escritura, incluida la coincidencia de tipos en campos anidados. Si cambió, consulta de nuevo antes de guardar. Las vistas, series temporales, colecciones capped o internas y documentos proyectados quedan en modo de inspección.
- **Agregación** ejecuta pipelines de lectura. Prueba `[{"$match":{"activo":true}},{"$count":"activos"}]`. El panel incluye tiempo máximo de 1 a 120 segundos y cancelación por operación. La cancelación detiene la espera de Kubo, mientras que `maxTimeMS` limita la ejecución en MongoDB. Guarda favoritos de texto de forma explícita. Cuando activas el historial, este registra fecha, duración, motor y resultado de la ejecución.
- En **Estructura** puedes consultar opciones, índices y validadores, crear índices ascendentes o descendentes de uno o varios campos, y configurar la validación de la colección. Crear una colección permite inicializar una base vacía. Renombrar conserva el contenido y exige un destino libre. El borrado de un documento, índice, colección o base requiere la confirmación indicada en pantalla.

El panel muestra 20 documentos por página y hasta 8 MiB de texto por respuesta. Una vista previa de un documento individual que supera ese límite incluye su identificador cuando cabe. La edición condicional admite documentos completos de hasta 256 KiB y estructura anidada acotada. Si un documento supera esos límites o contiene un formato ambiguo en Extended JSON, usa el respaldo BSON. Esta edición condicional utiliza `$getField`, disponible desde MongoDB 5.0. [MongoDB `$getField`](https://www.mongodb.com/docs/manual/reference/operator/aggregation/getfield/)

## Importar, exportar y respaldar

| Acción | Formato | Destino |
|---|---|---|
| Exportar colección | JSONL, un documento Extended JSON por línea | Archivo nuevo elegido en el selector |
| Importar documentos | JSONL UTF-8 | Colección nueva confirmada |
| Respaldar colección o base | `.kubomongo`, BSON en bruto y metadatos | Archivo nuevo elegido en el selector |
| Restaurar colección o base | `.kubomongo` de Kubo para ese alcance | Colección o base nueva confirmada |

Los respaldos incluyen documentos, validadores, opciones admitidas e índices de claves ascendentes o descendentes. Para vistas, series temporales, colecciones capped, opciones de motor especiales o índices de texto, geoespaciales o hashed, usa la exportación JSONL de los datos que MongoDB permita leer. La importación JSONL genera un ObjectId cuando falta `_id`. Si un JSONL no conserva exactamente un documento BSON, la exportación marca el error y permite usar el respaldo BSON. El formato `.kubomongo` identifica el alcance y delimita las secciones con conteos para detectar archivos truncados. MongoDB aplica los índices TTL restaurados según sus reglas habituales.

**Consistencia.** Kubo lee los documentos y metadatos en streaming. Pausa las escrituras externas y cambios de estructura desde el inicio hasta el final del respaldo para que correspondan al mismo estado. El servidor standalone permite que otras sesiones escriban durante esta lectura. Para una restauración, Kubo prepara primero las colecciones temporales y, tras validar el archivo, las publica con un renombre que exige un destino libre. Un respaldo de base se publica colección por colección, por lo que una interrupción durante la publicación puede dejar parte de la base visible. Si hay un error, la limpieza comprueba el UUID de cada colección temporal y conserva los destinos ya publicados y los objetos de otras sesiones. [MongoDB `renameCollection`](https://www.mongodb.com/docs/v8.0/reference/command/renamecollection/)

El progreso cuenta documentos y bytes procesados. Puedes cancelar antes de publicar el archivo o los nombres definitivos. Una vez iniciada la publicación, Kubo espera su resultado para evitar estados ambiguos. Los respaldos y exportaciones se publican desde un archivo temporal junto al destino. Con espacio suficiente, el tamaño total depende del servidor y del sistema de archivos. Kubo pide terminar la transferencia activa de una sesión antes de escribir desde esa misma sesión.

## Verificación

La integración usa un servidor autenticado desechable y comprueba CRUD BSON, conflictos, índices, validadores, JSONL, respaldos y restauración. La evidencia disponible corresponde a MongoDB Community 8.0.38 en macOS ARM64 sobre IPv4. También hay pruebas de interfaz con un cliente inyectado. La integración con perfiles autenticados en Keychain/Secret Service, Linux e IPv6 queda por verificar.

```sh
cargo test --locked --manifest-path src-tauri/Cargo.toml mongo::
npm exec -- vitest run src/features/databases/mongo/MongoWorkspace.test.tsx
KUBO_MONGO_BIN=/ruta/absoluta/a/mongod node scripts/test-mongo.mjs
```

El script necesita un `mongod` existente o previamente verificado. Levanta únicamente un proceso propio con un puerto dinámico en `127.0.0.1` y un directorio temporal que retira al terminar.
