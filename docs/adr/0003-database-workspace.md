# ADR 0003 — Administrador visual por adaptadores

Estado: aceptado para la primera vertical tras aprobación del diseño y mockup por
el propietario el 28 de noviembre de 2026. La implementación y evidencia se
registran por separado; este ADR no certifica funciones no construidas.

Se mantiene Tauri/React/Rust. PostgreSQL es la primera vertical con conexiones,
exploración, edición visual, estructura y SQL libre. tokio-postgres sustituye a
SQLx como candidato de este adaptador: su protocolo simple transmite resultados
arbitrarios como texto conservando precisión, admite scripts/resultados múltiples
y expone cancelación PostgreSQL. Las escrituras visuales usan parámetros y no
concatenan valores. Tokio/futures-util soportan sesiones y consumo incremental.

Dos conexiones independientes separan el editor (incluidas sus transacciones)
del navegador y las ediciones visuales. Credenciales solo durante autenticación,
sin persistir perfiles o secretos en esta vertical. Loopback únicamente; no TLS
remoto hasta diseñar y verificar esa capacidad. No ejecutar comandos shell.

MySQL/MariaDB, SQLite y MongoDB tendrán adaptadores propios; no se convierten en
conexiones ficticias. Los respaldos y administración avanzada siguen el alcance
aprobado y necesitan su siguiente entrega. Las pestañas no implementadas no se
muestran como operativas.

Referencias: https://docs.rs/tokio-postgres/latest/tokio_postgres/struct.Client.html
