# Bases de datos — primera entrega funcional

Estado: propuesta pendiente de revisión del propietario. No implementada.

## Objetivo y alcance
Convertir la sección Bases de datos del prototipo en un explorador real de bases
locales, conservando la interfaz minimalista actual. La petición del propietario
prioriza este módulo sobre la gestión de servicios del plan de fase 2. No se
cambia Tauri/React/Rust ni se inicia o modifica un servicio externo.

Primera entrega propuesta: conectar con PostgreSQL, MySQL/MariaDB o un archivo
SQLite existente; listar tablas, examinar columnas y consultar filas por páginas.
PostgreSQL está instalado en este Mac; XAMPP proporciona MariaDB, aunque detectar
un ejecutable no autoriza a iniciarlo ni demuestra que acepte conexiones.
SQLite no requiere un servidor instalado: se selecciona explícitamente un archivo.
MongoDB queda para un adaptador posterior.

## Alternativas y decisión propuesta
1. Drivers Rust con SQLx (recomendado). Adaptadores para los tres motores, errores
   tipados, límites y consultas parametrizadas. Añade dependencias de compilación;
   mantiene las credenciales y las conexiones en el núcleo.
2. Ejecutables psql/mysql/sqlite3 existentes. Evita parte de las dependencias, pero
   exige clientes externos y manejo específico de salida, cancelación y errores;
   no garantiza disponibilidad en los equipos de quienes instalen Kubo.
3. Cliente SQL completo en una sola entrega. Incluye edición, consultas libres,
   importación y backups, pero amplía sustancialmente la validación necesaria.

El agente propone la alternativa 1 con el alcance incremental anterior. No se
registra como decisión aprobada hasta la respuesta del propietario.

## Flujo y presentación
- Lista lateral de conexiones creadas por el usuario, inicialmente vacía. Un motor
  detectado no crea una conexión autenticada ni filas de ejemplo.
- Acción «Nueva conexión»: motor, nombre, host local, puerto, base, usuario y
  contraseña; SQLite usa un selector nativo de archivo existente.
- «Conectar» verifica credenciales y muestra progreso, éxito o un error accionable.
- Tras conectar: árbol de tablas con sus esquemas cuando corresponda, pestañas
  «Datos» y «Estructura», actualizar, desconectar y paginación anterior/siguiente.
- Datos muestra columnas y valores reales; Estructura muestra nombre, tipo,
  nulabilidad y clave primaria cuando el motor lo permita.
- No se muestran pestañas o acciones sin implementación. Tooltips en los controles,
  nombres accesibles, foco visible, navegación por teclado y estados vacíos claros.
- La búsqueda de la barra superior filtra tablas en esta sección; no redirige a
  Inicio ni envía una consulta SQL arbitraria.

Esquema de organización, usando las superficies y tokens actuales:

    Bases de datos                       [Nueva conexión]
    Conexiones / tablas    | Base / tabla       [Actualizar]
    conexión elegida       | [Datos] [Estructura]
      esquema.tabla        | tabla de resultados reales
                           | [Anterior] página N [Siguiente]

En ventanas compactas los selectores ocupan la parte superior; la tabla puede
hacer scroll dentro de su panel sin desbordar toda la aplicación.

## Conexiones, permisos y datos
- Primera entrega limitada a loopback: localhost, 127.0.0.1 y ::1. El adaptador
  normaliza localhost a loopback y no resuelve hosts arbitrarios. Puertos 1–65535.
  Conexiones remotas/TLS/SSH se diseñarán aparte, no se degradan silenciosamente.
- Usuario y contraseña se introducen explícitamente. No se inspeccionan configs,
  archivos de credenciales, llaveros existentes o bases personales automáticamente.
- Las conexiones viven durante la sesión. No se persisten perfiles ni secretos en
  esta entrega. La UI limpia el campo de contraseña tras el intento; Rust conserva
  únicamente lo necesario para la sesión y nunca serializa opciones ni secretos.
- Listas de sesiones y operaciones pertenecen al estado administrado por Rust;
  React recibe identificadores de conexión y objetos de resultado, no contraseñas.
- SQLite: seleccionar, canonicalizar y comprobar un archivo regular existente;
  abrir en modo de solo lectura, sin creación ni modificación de esquema.
- PostgreSQL/MySQL: sesión/transacción de solo lectura para las operaciones de
  exploración. Solo consultas internas de metadatos y lectura de tablas base;
  no se ejecutan vistas, funciones elegidas por el usuario ni SQL libre.
- Los identificadores de esquema/tabla/columna se obtienen de metadatos y se
  validan contra esa lista antes de componer SQL. Se escapan con las reglas del
  motor; no se confunden identificadores con parámetros de valores.
- Los valores de filtros/límites se enlazan como parámetros. No se invoca shell.

## Límites y ciclo de vida
- Máximo cinco conexiones activas y una operación de exploración por conexión.
- Conexión y consultas con plazo de diez segundos y cierre de conexiones fallidas.
  Usar límites de ejecución del servidor cuando el motor los ofrezca y cancelación
  o interrupción específica del driver. Cerrar un socket no demuestra por sí solo
  que el servidor detuvo una consulta. Timeout invalida el resultado y descarta la
  sesión; si no se comprueba la detención, la UI y la evidencia explican esa
  limitación, sin prometer cancelación absoluta.
- Páginas de 100 filas; pedir una fila adicional determina si existe página siguiente.
  Orden por clave primaria cuando exista. Sin clave se avisa que el orden puede
  variar; no se promete una instantánea consistente mientras otro proceso escribe.
- Celdas limitadas a 4 KiB de presentación y respuesta de hasta 1 MiB, con indicación
  de truncado. Las consultas limitan el tamaño de las proyecciones antes de traerlas
  a memoria. La siguiente página continúa desde las filas efectivamente entregadas,
  no desde un avance fijo de 100 si se alcanzó antes el límite de bytes. Si ni una
  fila cabe después de limitar celdas, se informa del límite sin saltar registros.
  No se carga la tabla entera para paginar o contar filas.
- NULL se distingue de texto vacío; binarios se representan como tales; enteros
  grandes y decimales no pasan por Number de JavaScript con pérdida de precisión.
- Desconectar y cerrar Kubo libera conexiones. Cambiar conexión/tabla invalida
  respuestas anteriores y limpia datos anteriores antes de presentar un error.
- Errores traducidos a categorías: autenticación, conexión rechazada, timeout,
  permisos, archivo inválido y sesión expirada. No se devuelve el texto crudo del
  driver si puede contener credenciales, rutas innecesarias o datos sensibles.

## Arquitectura y dependencias propuestas
Se conserva React → IPC Tauri → núcleo Rust. Antes de instalar dependencias se
registrará ADR 0003 como aprobado y se fijarán versiones compatibles en lockfiles.
SQLx aporta drivers PostgreSQL, MySQL/MariaDB y SQLite sin requerir las herramientas
CLI del sistema. El selector de SQLite se abre desde Rust mediante el plugin de
Diálogo de Tauri; no se expone acceso general al sistema de archivos al frontend.

Unidades previstas:
- src/features/databases/: página, formulario de conexión, árbol, resultados,
  tipos de IPC, cliente y gestión de estado/pruebas.
- src-tauri/src/databases/: contratos, registro de sesiones, validación y
  adaptadores por motor; tests separados de conectividad y representación.
- src-tauri/src/lib.rs: registro de estado y comandos específicos; permisos IPC
  limitados a la ventana local, siguiendo la configuración existente.
- src/App.tsx: sustituir la pantalla pendiente e integrar búsqueda contextual.
- docs/: ADR, instrucciones, alcance y evidencia de cada motor/plataforma.

Comandos de dominio: conectar, desconectar, listar tablas, describir tabla y leer
página. No habrá un comando genérico que ejecute cualquier SQL recibido del IPC.
Los nombres exactos y DTO se concretan en el plan después de aprobar el alcance.

## Verificación y aceptación
- SQLite temporal creado para las pruebas: conexión, esquema, paginación, NULL,
  texto Unicode, identificadores con comillas y contenido grande. El hash del archivo
  de prueba permanece igual después de la exploración.
- PostgreSQL y MariaDB aislados para integración en CI: autenticación fallida,
  permisos insuficientes, lectura real y ausencia de escrituras. Docker puede ser
  una herramienta de CI; nunca un requisito del usuario final.
- Validación de host, puertos y archivo; timeout real por motor, límites, tipos y
  desconexión. Prueba de paginación truncada por bytes sin omitir filas y caso en
  que una fila no cabe en el presupuesto.
- UI: estados vacíos, error/reintento, formulario accesible, navegación, resultados
  obsoletos, paginación y teclado. Fixtures solamente en pruebas.
- Smoke de Tauri en Linux y prueba de la app en este Mac. Las bases del propietario
  solo se usan si él elige una conexión e introduce sus credenciales en la app.
- Tests/lint/build frontend y tests/fmt/clippy Rust. Si un motor o plataforma no
  puede verificarse, se documenta como pendiente, sin sustituir datos por ejemplos.

## Entregas posteriores
Editor SQL con cancelación y resultados acotados; persistencia de perfiles y
secretos en el almacén seguro del SO; edición con confirmación; crear/eliminar
bases; exportar/restaurar respaldos; MongoDB y conexiones remotas seguras.

## Referencias técnicas
- SQLx: https://docs.rs/sqlx/latest/sqlx/
- Parámetros: https://docs.rs/sqlx/latest/sqlx/fn.query.html
- Diálogo de Tauri: https://v2.tauri.app/plugin/dialog/
