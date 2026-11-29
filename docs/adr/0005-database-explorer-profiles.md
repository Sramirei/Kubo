# ADR 0005 — Explorador PostgreSQL y perfiles locales sin contraseña

Estado: implementado, 2026-11-29. Continúa ADR 0003 y 0004.

## Contexto y decisión
La sesión plana ocultaba los esquemas vacíos, el selector de motor parecía roto y
el formulario requería activar «Enviar valor» para editar muchos campos. Se mantiene
React/Tauri/Rust y el adaptador PostgreSQL; no se añade ninguna dependencia.

El navegador usa conexión → base → esquema → tabla, inspirado en el
[navegador de DBeaver](https://dbeaver.com/docs/dbeaver/Database-Navigator/), con
resumen de base y menús por nivel. La inserción usa un selector Valor/NULL/Predeterminado;
se conserva la distinción de SQL y no se evalúan expresiones introducidas como valores.
El selector de motor es navegable y explica la disponibilidad de otros adaptadores.

## Alternativas consideradas
- Conservar una sesión plana y añadir botones: no resuelve esquemas vacíos ni el
  destino de las acciones de base; se descarta.
- Guardar credenciales en JSON o localStorage: se descarta. La contraseña no debe
  persistir sin un almacén seguro del sistema.
- Perfil nativo de metadatos y credencial solo en memoria: elección de implementación.
  Permite reconectar tras reiniciar sin añadir infraestructura ni guardar secretos.

## Persistencia
`connections.json` en app_config_dir, escritura mediante tempfile, sync y reemplazo
atómico. Esquema tipado sin campo password y deny_unknown_fields. Máximo 100 perfiles;
lectura acotada a 256 KiB. Nombre, host, puerto, base y usuario se guardan después
de conectar, con opción Solo esta sesión. No se reconecta automáticamente.
Desconectar conserva perfil; Eliminar conexión borra perfil y sesión, no datos.
Config PostgreSQL (incluida credencial) permanece en memoria mientras hay sesión
para abrir otra base o una conexión de mantenimiento; nunca vuelve a JavaScript.

## Administración de bases
`db_server_catalog` consulta pg_database y esquemas con USAGE. Los nombres de base
sin permiso CONNECT aparecen deshabilitados; no se listan bases plantilla ni
esquemas del sistema. Hasta 2000 entradas por catálogo; el exceso se informa.
Cambiar de base conecta primero y cierra después; falla sin perder la sesión previa.
Se requiere una plaza temporal dentro del límite de cinco sesiones.

Renombrar/eliminar exige confirmación escribiendo la base actual. El núcleo valida
identificadores por bytes, usa identificadores SQL entrecomillados y una conexión
de mantenimiento a postgres. Ver [ALTER DATABASE](https://www.postgresql.org/docs/current/sql-alterdatabase.html)
y [DROP DATABASE](https://www.postgresql.org/docs/current/sql-dropdatabase.html).
Comprueba existencia, propiedad y destino antes de cerrar sesiones. Excluye operaciones
activas en sus sesiones; nunca usa FORCE, CASCADE ni pg_terminate_backend.
Las sesiones propias se cierran antes de DDL; el resultado incluye sus IDs incluso
si el servidor rechaza luego la operación, para reconciliar la UI. No se promete
atomicidad entre cierre de sesión y DDL. Otras conexiones pueden bloquear la acción.
postgres/template0/template1 están protegidas. Se actualizan los perfiles afectados
solo si PostgreSQL confirma la operación. Tras renombrar se requiere reconectar.

## Límites y comprobación
Loopback únicamente: localhost/local host/127.0.0.1/::1. Remoto con TLS, almacén
seguro de contraseñas, reconexión automática y otros motores quedan pendientes.
SQL/borradores/transacciones no se persisten. Los datos confirmados pertenecen a
PostgreSQL y sobreviven al cierre de Kubo.

Tests: formularios, búsqueda/esquemas, navegación, preservación ante fallo, confirmación,
perfiles, permisos IPC; integración real en cluster desechable para catálogo, esquema
vacío, cambio de base, renombrado, borrado y rechazo ante un cliente externo que
permanece operativo. Prueba renderer separada de la integración nativa.
