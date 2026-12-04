# Servicios propios B1: PostgreSQL y Apache/PHP

Alcance autorizado por «Empecemos con eso» (2026-12-02): empezar la entrega B de
PUBLIC_READINESS. Decisiones de implementación dentro de Tauri/Rust/React existente;
no se autoriza instalación de sistema ni control de servicios externos.

## Entrega verificable

Gestor persistente de instancias propias, UI en Inicio, crear/iniciar/detener/reiniciar,
acciones por grupo con resultados individuales, logs acotados y errores reales.
PostgreSQL reutiliza postgres/initdb/psql compatibles de una instalación detectada;
Apache/PHP reutiliza DomainManager y su supervisor en una raíz propia por instancia.
Datos/configuración bajo app_data/services; socket PG corto/privado en /tmp.
No adopta PIDs persistidos ni mata procesos por puerto. Sin autoarranque al reabrir.
MySQL/MariaDB, instalación del stack, Windows y pausa segura permanecen pendientes.
No cerrar R02 completo ni CU-INS por completar B1.

## PostgreSQL

Nueva instancia privada: usuario del SO, contraseña inicial elegida por la persona,
SCRAM en TCP 127.0.0.1 y peer en socket privado. Contraseña llega al inicializador
por pipe, nunca argv/env/archivo; no se conserva ni aparece en respuestas/logs.
Comprobar salud con psql sin prompt sobre socket propio, verificando data_directory.
La UI informa host/puerto/base/usuario y permite abrir el diálogo de conexión,
pidiendo la contraseña normal; recordar conexión sigue siendo opt-in ya existente.

Supervisor del mismo ejecutable con grupo privado y pipe de propiedad. Durante
inicialización o ejecución EOF del padre detiene únicamente sus hijos. PostgreSQL
recibe SIGINT para cierre rápido con rollback; timeout antes de terminar el grupo
propio. Mantener el líder vivo hasta finalizar limpieza evita usar PGID/PID reciclados.
El estado se basa en Child y salud, no en un puerto abierto. Cambio de major o
marcador/ruta inválida impide arrancar; no hay migración/adopción de datadir.

## Apache/PHP

Instancia DomainManager aislada por servicio, dominio .localhost de ID propio,
puerto alto y docroot propio con página inicial mínima. Reutiliza validaciones,
prueba PHP, logs y ciclo de vida del supervisor existente. No modifica dominios ya
registrados ni configuraciones/htdocs de XAMPP. No aplica hosts ni privilegios.

## Persistencia y operaciones

Registro versionado, IDs hex aleatorios, rutas fijas derivadas del ID y marcador de
propiedad; archivos privados, rechazo de symlinks y publicación atómica. Nunca
borrar un directorio del usuario. Preparación incompleta permanece como error y no
se presenta lista para arrancar. Crear instancia siempre es explícito.
Mutaciones serializadas; listar no debe esperar toda una inicialización. Estados
preparando/iniciando/activo/deteniendo/detenido/error y salud independiente.
Cierre nativo invalida operaciones nuevas y cierra los handles propios, incluidos
trabajos en preparación. Detener/reiniciar avisa del rollback de transacciones.

## Aceptación

Tests unitarios de rutas/puertos/registro y preservación; integración en raíces
nuevas desechables, jamás personal5432: preparar/start/SQL/readiness, reiniciar
conservando datos, parada y cierre forzado, puerto ajeno intacto, contraseña no
persistida/logueada. Apache con HTTP/PHP real y proyecto propio preservado.
UI con fixtures separados de las pruebas nativas; lint/build/fmt/Clippy y suites
existentes. Registrar Linux/Intel y ventana nativa no probados como pendientes.

Fuentes: PostgreSQL 18 initdb y server-shutdown oficiales; implementación actual
DomainManager/supervisor y scripts desechables PostgreSQL/MariaDB. Sin dependencias
nuevas: getrandom, tempfile, serde y libc ya presentes.
