# Respaldos PostgreSQL

En **Bases de datos**, abre una conexión PostgreSQL local y selecciona **Respaldos**. Kubo usa las herramientas `pg_dump` y `pg_restore` de una instalación existente con la misma versión principal que el servidor. El rol de la conexión debe poder leer todos los datos que se quieren respaldar. Para restaurar también necesita el atributo `CREATEDB`, conexión a la base de mantenimiento `postgres` y los permisos que requieran los objetos del archivo.

## Guardar un respaldo

Pulsa **Guardar respaldo…** y elige una carpeta y un nombre disponible en el selector nativo. El archivo `.dump` contiene el respaldo lógico de una base en formato custom de PostgreSQL. Incluye los objetos y datos que exporta `pg_dump`, como esquemas, tablas, secuencias, restricciones y privilegios sobre los objetos. El archivo refleja una instantánea de los datos confirmados. Guárdalo en una ubicación protegida, porque puede contener datos sensibles.

Kubo muestra los bytes escritos en disco y publica el archivo al completar `pg_dump`. Escribe primero un archivo temporal privado en la carpeta elegida. Si otro proceso ocupa el destino, el archivo de ese proceso se conserva. El único límite de tamaño impuesto por el guardado es el de los recursos disponibles.

## Restaurar en una base nueva

1. Escribe un nombre disponible y repítelo para confirmar.
2. Pulsa **Elegir respaldo y restaurar…** y elige un archivo custom de origen confiable. PostgreSQL ejecuta las instrucciones SQL incluidas durante la restauración. [Documentación de PostgreSQL sobre pg_restore](https://www.postgresql.org/docs/current/app-pgrestore.html#APP-PGRESTORE-DESCRIPTION).
3. Al completarse, la base aparece en el catálogo con el nombre que confirmaste. Puedes abrirla desde el árbol de conexiones.

Kubo comprueba el formato y el índice del archivo con `pg_restore`. Carga los datos en una base temporal nueva en una sola transacción y asigna el nombre confirmado después de que la transacción termina correctamente. PostgreSQL aplica los permisos, la disponibilidad de los roles y extensiones y la compatibilidad del archivo. `CREATE DATABASE` usa `template0` con los valores predeterminados del servidor de destino. Los roles globales, los tablespaces globales, la configuración del servidor y la configuración y los permisos a nivel de la base deben prepararse por separado. El respaldo conserva las referencias a roles y tablespaces usados por objetos. [Alcance de pg_dump](https://www.postgresql.org/docs/current/app-pgdump.html).

## Progreso, cancelación y cierre

El guardado muestra el tamaño escrito. La restauración indica las fases de validación, creación, carga y finalización según avanzan las operaciones. Hay una operación activa a la vez. **Cancelar operación** detiene la herramienta que Kubo abrió y deja que termine la limpieza. La publicación final se completa una vez iniciada.

Si la restauración falla, Kubo intenta eliminar únicamente la base temporal cuyo identificador coincide con el que creó. PostgreSQL puede impedir la limpieza si hay conexiones activas. Kubo conserva esas conexiones e indica el nombre de la base temporal para que puedas revisarla. Al cerrar la aplicación normalmente, el gestor cancela las operaciones activas y espera su limpieza.

## Verificación

El caso ignorado `postgres_backups_roundtrip` requiere un PostgreSQL desechable en loopback y la variable `KUBO_TEST_PG_ISOLATED=1`. `node scripts/test-postgres.mjs --backups` inicia y retira automáticamente un clúster privado con herramientas existentes. También se puede iniciar con `--ui` y pasar su puerto y usuario mediante `KUBO_TEST_PG_PORT` y `KUBO_TEST_PG_USER`. Para un clúster privado que exija contraseña, usa `KUBO_TEST_PG_PASSWORD` solo en el entorno del proceso de prueba.

```sh
cargo test --locked --manifest-path src-tauri/Cargo.toml postgres_backups_roundtrip -- --ignored
npm test -- src/features/databases/BackupPanel.test.tsx
```
