# Correcciones de la auditoría inicial de Kubo

Objetivo: corregir defectos reproducidos de la auditoría del 30 de noviembre,
conservando la integración local de motores de esta rama y los archivos del usuario.
No instalar software, controlar servicios ajenos ni publicar una versión automáticamente.

## Primera tanda

1. C1: alinear el test asíncrono de reconexión con los wrappers IPC que ejecutan
   llavero en `spawn_blocking`. Validar Keychain + PostgreSQL desechable; Linux
   Secret Service y el estado de CI requieren su ejecución Linux.
2. E5/E6: archivos de respaldo/claves con 403 y directivas comunes `.htaccess`
   mediante módulos existentes del proveedor. Regresión HTTP con Apache propio.
3. E12/E13: MIME de GIF/MJS/TTF y proyectos HTML/HTM, conservando protección de
   raíz de frameworks y la dependencia actual de Apache/mod_php.
4. Suites Rust, formato, Clippy, compilación nativa y documentación de resultados.

## Pendientes siguientes

- E4: implementación y validación macOS completadas en la segunda tanda; falta
  ejecutar las regresiones Linux configuradas en CI.
- E1/E2/E3/E7–E11/E14/E18: navegación, catálogo, SQL, filtros/orden, reconexión,
  claves naturales y confirmación nativa de operaciones antiguas PostgreSQL.
- M1–M5/M7: CSV convencional SQLite junto a formato tipado explícito, diagnósticos,
  coherencia de filtros, continuidad SQL MySQL y pruebas/autenticación por motor.
- E15–E17: navegación y ayuda/valores iniciales de formularios.
- R02/R09 y distribución: diseño y entrega por fases independientes; no se
  presentan como corregidos por completar administración de bases de datos.

El alcance y las pruebas históricas están en VALIDATION.md. Una suite verde
no sustituye los casos concretos de la auditoría ni confirma CI remoto.

## Resultado de la primera tanda

Implementación y verificación macOS completas: 70 Rust + doc-tests, 13 pruebas
explícitas de dominios (cuatro con Apache real), reconexión PostgreSQL/Keychain,
Clippy/formato/diff y compilación desktop debug correctos. Detalles y límites en
[VALIDATION.md](../../VALIDATION.md). C1 tiene corregida la ruta de ejecución del
test, pero falta comprobar Linux/CI. E4 y el resto de pendientes siguen abiertos.

## Segunda tanda — E4

Supervisor del mismo ejecutable y tubería de propiedad privada, sin dependencia
ni instalación adicional. Parada del grupo completo conservando su identidad;
no se recuperan PIDs ni se controlan puertos ajenos. Regresión con padre SIGKILL
y trabajador PHP activo, listener ajeno y proyecto preservados. Modo interno
compilado comprobado por smoke HTTP separado. Rust/Clippy/build macOS correctos.
Detalles: [ADR 0009](../../adr/0009-domain-process-supervisor.md).
Linux sigue pendiente de corrida real; se amplió CI para ejecutarla.
