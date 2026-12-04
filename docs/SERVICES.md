## Ampliación B2 — 2026-12-04

**Catálogo** y el asistente inicial instalan paquetes privados y preparan las instancias.
Ahora también existe MySQL propio con contraseña inicial, socket privado, controles
iniciar/detener/reiniciar, logs y conexión al editor MySQL. PostgreSQL conserva su
adaptador; Apache/PHP propio incluye PHP-FPM supervisado. [Guía de instalación](INSTALLATION.md).
La preparación manual descrita abajo continúa reutilizando proveedores detectados.

# Instancias propias de Kubo — B1

En **Inicio → Instancias propias de Kubo**, «Preparar instancia» crea datos y
configuración separados usando un proveedor instalado. No instala servidores,
no adopta procesos y no abre automáticamente las bases que ya tengas en XAMPP,
Postgres.app u otra aplicación. Para esas bases utiliza **Bases de datos → Nueva
conexión**, con el servidor externo activo y tus credenciales.

## Uso

1. Elige PostgreSQL o Apache/PHP disponible, un nombre y un puerto libre ≥1024.
   El puerto 5432 se reserva para evitar confundir instancias nuevas con existentes.
2. PostgreSQL pide una contraseña inicial de 8–1024 bytes y usa el usuario del SO
   como administrador de la nueva instancia. Guarda esa contraseña: la preparación
   no la conserva. Apache/PHP crea un docroot privado con una página inicial mínima.
3. Inicia la instancia. PostgreSQL verifica `data_directory` mediante una consulta
   en su socket privado; Apache comprueba una respuesta PHP propia con el Host correcto.
   La salud mostrada corresponde al arranque; después se observa la vida del proceso,
   sin afirmar monitorización continua de consultas ni del contenido del sitio.
4. **Conectar** abre el formulario PostgreSQL con host, puerto, base y usuario;
   introduce la contraseña. Guardarla sigue dependiendo de la opción del formulario
   y del almacén seguro existente. **Abrir sitio** usa el dominio `.localhost` propio.
5. Detener/reiniciar requiere confirmación: PostgreSQL revierte transacciones abiertas
   y cierra conexiones; los datos confirmados se conservan. Las acciones de grupo
   incluyen exclusivamente las instancias registradas y muestran errores individuales.
6. Los logs contienen los últimos 16 KiB de esta sesión. Cerrar Kubo detiene los
   procesos propios, también si se termina abruptamente su proceso padre. Al reabrir
   no hay autoarranque; los datos permanecen en la carpeta de aplicación.

## Límites de seguridad

- Raíz privada `app_data/services`, marcador, registro versionado, IDs aleatorios,
  permisos 0700/0600, archivos publicados atómicamente y bloqueo exclusivo del
  registro entre procesos. Rutas derivadas del ID;
  rechazo de enlaces simbólicos en los archivos y directorios controlados.
- Solo proveedores enumerados detectados, argumentos estructurados, loopback y sin
  shell. PostgreSQL exige `postgres/initdb/psql` de la misma versión mayor (14–18).
  Un cambio de major impide arrancar; Kubo no migra esos datos automáticamente.
- Contraseña de preparación por tubería privada a `initdb`; nunca argv, variables
  de entorno, configuración, logs o respuesta. La autenticación TCP es SCRAM;
  el socket privado usa peer del usuario local. No se transmite la contraseña a MCP.
- Procesos supervisados con `Child`, grupo propio y tubería de propiedad; sin adoptar
  PID persistido ni detener al propietario de un puerto. EOF solicita cierre rápido
  de PostgreSQL y hay un límite antes de terminar exclusivamente su grupo anclado.
- Preparación interrumpida queda incompleta y no puede arrancar. Se conserva para
  diagnóstico; crea otra instancia. No se elimina automáticamente ningún datadir.

## Pendiente

MySQL/MariaDB gestionados, instalación/descargas, pausa/reanudación segura,
eliminación desde UI, migración de versiones mayores y gestión de servicios ajenos.
Máximo 16 instancias registradas. Esta entrega no cierra R02 completo ni la paridad
con XAMPP. Apache exige mod_php compatible; no incluye PHP-FPM. PostgreSQL 18.6 y
Apache de XAMPP se verificaron en macOS ARM64; Linux, Intel y otras distribuciones
requieren aceptación propia. Windows/Laragon permanece fuera de esta entrega.

## Pruebas reales, siempre desechables

```sh
KUBO_TEST_OWNED_SERVICES=1 cargo test --locked --manifest-path src-tauri/Cargo.toml services::tests::native --lib -- --ignored --test-threads=1
```

La orden crea raíces nuevas, puertos aleatorios distintos de 5432 y datos ficticios;
requiere PostgreSQL compatible y Apache/mod_php existentes. Falla si faltan, sin
instalarlos ni sustituirlos por mocks. Los helpers internos ignorados no se ejecutan
por separado. Ver [VALIDATION.md](VALIDATION.md) para resultados y límites actuales.

Después de compilar, la misma suite puede usar el supervisor PostgreSQL de producción
definiendo `KUBO_TEST_SERVICE_BINARY` con la ruta absoluta del ejecutable. Ese selector
existe solamente en el test; el ejecutable de producción no lee dicha variable.
`node scripts/test-domain-supervisor.mjs` verifica además el supervisor Apache compilado.
