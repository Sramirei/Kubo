# Casos de uso y pruebas de aceptación

Fecha: 1 de diciembre de 2026. Base: `docs/REQUIREMENTS.md` (R01–R10) y el diseño de bases de datos.
Este documento define **qué debe poder hacer una persona que instala Kubo desde cero** y qué prueba lo comprueba.
Un caso solo cuenta como cumplido si su prueba pasó contra la función real; los puentes simulados de Playwright
validan la interfaz, no los adaptadores nativos.

## Cómo se ejecuta

En macOS con Chrome instalado, sin descargar otro navegador:

```sh
KUBO_CHROME_CHANNEL=chrome npx playwright test tests/acceptance/ --fully-parallel --workers=4
```

Sin `KUBO_CHROME_CHANNEL`, se usa el Chromium configurado por Playwright. Ejecuta
una invocación del runner; `--fully-parallel` paraleliza sus casos independientes.


| Capa | Comando | Qué demuestra | Qué NO demuestra |
|---|---|---|---|
| Interfaz, auditoría de controles | `npx playwright test tests/acceptance/ui-audit.spec.ts` | Ningún botón/casilla/línea sobrante, muerto, sin nombre o sin explicación; sin desbordamientos | Que el adaptador nativo funcione |
| Interfaz, aceptación por requisito | `npx playwright test tests/acceptance/requirements.spec.ts` | Qué requisitos tienen interfaz y cuáles no | Comportamiento nativo |
| Núcleo Rust, motores reales | `node scripts/test-postgres.mjs`, `node scripts/test-mysql.mjs`, `KUBO_MONGO_BIN=<binario verificado> node scripts/test-mongo.mjs`; SQLite: `cargo test --locked --manifest-path src-tauri/Cargo.toml sqlite::` | Operaciones contra servidores desechables o archivos SQLite reales | Recorrido completo por la interfaz nativa |
| Smoke de ventana nativa | `npm run desktop:build -- --debug --ci` y `node scripts/native-smoke.mjs` (Linux, `tauri-driver`) | Arranque y recorridos concretos que implementa el smoke, incluido PostgreSQL | Paridad completa, todos los errores o macOS visual |
| Supervisor compilado y Apache | `node scripts/test-domain-supervisor.mjs`; `cargo test --locked --manifest-path src-tauri/Cargo.toml domains:: -- --include-ignored` | HTTP real y propiedad/cierre de procesos propios, incluidos SIGKILL y trabajador PHP | Recorrido visual de la ventana Tauri |
| Equipo limpio | Casos CU-INS-* (manuales, en una máquina virtual sin Apache/PHP/MariaDB) | El recorrido de instalación | — |

Convención: en `requirements.spec.ts`, `test.fail()` marca una **brecha conocida**: la prueba describe el comportamiento
esperado y hoy falla. Cuando la función exista, Playwright avisa («se esperaba un fallo») y se quita la marca.

## R01 Dashboard
| ID | Caso de uso | Pasos | Resultado esperado | Prueba |
|---|---|---|---|---|
| CU-R01-1 | Ver lo instalado | Abrir Inicio en un equipo con Apache, PHP y PostgreSQL | Cada servicio muestra versión, puerto y evidencia de estado | `R01 › muestra versión, puerto y estado` |
| CU-R01-2 | Distinguir desconocido de detenido | Servicio detectado sin comprobación de salud | Dice «Estado del servicio desconocido», nunca «Detenido» | `R01 › un servicio sin verificar…` |
| CU-R01-3 | Equipo limpio | Abrir Inicio sin nada instalado | Ningún servicio aparece como detectado; mensaje claro | `R01 › no muestra servicios inexistentes…` |
| CU-R01-4 | Actualizar | Pulsar «Actualizar» tras instalar algo | La lista cambia sin reiniciar Kubo | manual |

## R02 Servicios
| ID | Caso de uso | Resultado esperado | Prueba |
|---|---|---|---|
| CU-R02-1 | Iniciar, detener y reiniciar un servicio | Botones activos por servicio; estado real tras la acción | B1: `services::tests::native_postgres_lifecycle_and_authentication`, `native_apache_lifecycle`; UI `managed-services.spec.ts` |
| CU-R02-2 | Por grupo | «Iniciar propios» / «Detener propios» actúan sobre los servicios gestionados | B1: `native_foreign_listener_and_partial_group`, resultados por instancia |
| CU-R02-3 | Puerto ocupado | Error accionable que nombra el puerto y quién lo usa si se sabe; no mata procesos ajenos | B1: `native_foreign_listener_and_partial_group`, listener ajeno intacto |
| CU-R02-4 | Logs | Registros del servicio visibles y acotados | B1: logs nativos acotados en `native_postgres_lifecycle_and_authentication` y UI `ServicesPanel.test.tsx` |
| CU-R02-5 | Cierre de Kubo | Solo se detienen los procesos propios; tras cierre forzado, al reabrir Kubo detecta y recupera o avisa | `real_domains_forced_parent_exit_stops_apache`, smoke compilado y B1 `native_forced_parent_exit_stops_owned_group` |

B1 cubre PostgreSQL y Apache/PHP propios, con pruebas desechables. R02 completo
permanece abierto: faltan adaptadores MySQL/MariaDB, pausa segura y aceptación
multiplataforma. `native_initialization_cancelled_is_not_startable` cubre cancelación
de initdb sin marcador listo; `exclusive_registry_lease_prevents_multiple_owners`
cubre exclusión entre procesos. No se presenta el fixture negativo de R02 como
cobertura de esta implementación. Ver [SERVICES](SERVICES.md).

## R03 Proyectos
| ID | Caso de uso | Resultado esperado | Prueba |
|---|---|---|---|
| CU-R03-1 | Registrar carpeta con tecnología y comando | Formulario con carpeta, tecnología, comando; se guarda | `R03` (brecha) |
| CU-R03-2 | Quitar un proyecto | Solo se quita el registro; los archivos originales no se tocan sin confirmación | por escribir |

## R04 Catálogo
| ID | Caso de uso | Resultado esperado | Prueba |
|---|---|---|---|
| CU-R04-1 | Buscar e instalar una herramienta | Lista con versión, tamaño, origen y permisos; instalar pide consentimiento y muestra progreso | `R04` (interfaz positiva; nativo separado) |
| CU-R04-2 | Cancelar | Cancela cuando es seguro y limpia lo parcial | Installer.test.tsx; extracción/cleanup Rust; cancelación nativa B2 |

## R05 Lenguajes
| ID | Caso de uso | Resultado esperado | Prueba |
|---|---|---|---|
| CU-R05-1 | Ver runtimes | Node, PHP, Python… con versión; solo runtimes | `R05 › lista los runtimes` |
| CU-R05-2 | No tocar instalaciones externas | Sin botones de reemplazar o desinstalar | `R05 › no ofrece reemplazar…` |
| CU-R05-3 | Proponer runtimes ausentes | Catálogo ampliable | `R05` (brecha) |

## R06 Dominios locales
| ID | Caso de uso | Pasos | Resultado esperado | Prueba |
|---|---|---|---|---|
| CU-R06-1 | Dominio `.localhost` con proyecto PHP | Crear, iniciar, abrir | «PHP listo»; la URL responde | `R06 › lista dominios…`, nativo `domains` |
| CU-R06-2 | Sitio solo HTML | Carpeta con `index.html` | Se publica (XAMPP lo hace) | `real_domains_static_asset_types` |
| CU-R06-3 | Archivos sensibles | Carpeta con `backup.sql`, `.env`, `.git`, `composer.json` | 403 o 404, nunca 200 | `real_domains_audit_access_and_htaccess` y `real_virtualhost_framework_routes_and_access_guards` |
| CU-R06-4 | `.htaccess` habitual | Reglas de acceso, tipos, cabeceras, expiración, compresión | No responde 500 | `real_domains_audit_access_and_htaccess` |
| CU-R06-5 | Tipos de contenido | `.gif`, `.mjs`, `.ttf`, `.woff`, `.mp4`, `.pdf` | `Content-Type` correcto | `real_domains_static_asset_types` (GIF/MJS/TTF); ampliar cobertura de otros tipos |
| CU-R06-6 | `.test` con resolución local | Crear `.test`, ver el cambio, aplicar con consentimiento, revertir | Resuelve en el navegador y se revierte solo lo propio | `R06` (brecha) |
| CU-R06-7 | Conflictos | Puerto ocupado, nombre repetido, entrada de hosts ajena | Se detecta y se explica | unitarias existentes |
| CU-R06-8 | Eliminar | Quita la configuración y conserva el proyecto, con confirmación | `R06 › permite detener y eliminar…` |
| CU-R06-9 | Validación | `ejemplo.com`, `a b.test`, `.test` | Rechazo con mensaje | Rust: `validates_names_ports_and_injection` |
| CU-R06-10 | PHP + base de datos | Un proyecto con `mysqli`/`PDO` conecta a MariaDB local | Muestra datos reales | nativo manual (comprobado en MariaDB 10.11) |
| CU-R06-11 | HTTPS y 80/443 | Fuera del alcance actual; debe decirse | Texto honesto | por definir |

## R07 Administrador de bases de datos
Casos comunes a PostgreSQL, MySQL/MariaDB y SQLite; MongoDB usa su equivalente documental.

| ID | Caso de uso | Resultado esperado |
|---|---|---|
| CU-R07-01 | Conectar con credenciales | Éxito o error accionable; la contraseña no se guarda en el perfil, logs ni mensajes |
| CU-R07-02 | Recordar conexión | Al reabrir, reconecta sin pedir contraseña; «Olvidar» la borra del almacén seguro |
| CU-R07-03 | Explorar | Árbol de bases/esquemas/tablas; tablas con 2000+ objetos siguen siendo usables |
| CU-R07-04 | Leer datos | Paginación sin saltarse filas; NULL, vacío, bool, fecha, binario, JSON y números exactos se distinguen |
| CU-R07-05 | Ordenar y filtrar | Ordenar cualquier columna (incluso `json`); el filtro trata `%` y `_` como texto literal |
| CU-R07-06 | Vistas | Una vista con cualquier nombre de columna (p. ej. `t`) se abre |
| CU-R07-07 | Crear, editar, duplicar y eliminar registros | Cambios visibles en el motor; editar con clave primaria; duplicar con clave natural pide nueva clave |
| CU-R07-08 | Concurrencia | Si otra sesión cambió la fila, no se sobrescribe en silencio |
| CU-R07-09 | Tabla sin clave | Solo inspección y SQL explícito |
| CU-R07-10 | Editor SQL | Errores con mensaje y posición del servidor; scripts con varios resultados; cancelar de verdad |
| CU-R07-11 | Script con fallo | El resumen no cuenta como escritas filas que se revirtieron |
| CU-R07-12 | Estructura | Crear/renombrar/eliminar columnas e índices con vista previa y confirmación exacta |
| CU-R07-13 | Restricciones | PK/UNIQUE/CHECK/FK compuestas; rollback si falla |
| CU-R07-14 | Importar/exportar CSV | Ida y vuelta conserva NULL, vacío, Unicode y binarios; el CSV es legible en una hoja de cálculo |
| CU-R07-15 | Reinicio del servidor | Tras reiniciar el servidor, «Actualizar» reconecta o guía a reconectar |
| CU-R07-16 | Cierre | Con operaciones activas avisa y cancela con limpieza |
| CU-R07-17 | Permisos insuficientes | Mensaje accionable, sin ocultar el motivo |
| CU-R07-18 | Cambiar de motor | Los borradores de SQL de cada motor se conservan |
| CU-R07-19 | Renombrar la base conectada | Se renombra y la sesión se reconecta o cierra con aviso, sin esperar al límite de 5 s |

Pruebas existentes que cubren parte: `postgres_workspace_roundtrip*`, `structure_postgres_roundtrip*`, `mysql_mariadb_roundtrip`, `postgres_backups_roundtrip`.
CU-R07-05, 06, 10, 11 y 15 tienen cobertura nativa en
`src-tauri/src/databases/acceptance_tests.rs`, ejecutada con
`node scripts/test-postgres.mjs --acceptance`. El runner crea un clúster desechable
loopback en un puerto aleatorio distinto de 5432, ejecuta los casos en serie
(el caso 15 reinicia ese clúster) y lo detiene/elimina al terminar. No usa perfiles
ni servidores personales. CU-R07-19 sigue cubierto por
`postgres_workspace_roundtrip_explorer`.

- 05: JSON y filtros literales de `%`, `_` y barra inversa; orden nativo de dominios
  numéricos y fallback textual cuando PostgreSQL no tiene comparación.
- 06: vista con columna `t`, abierta como solo lectura.
- 10: resultados múltiples, SQLSTATE/mensaje estructural seguro/posición original,
  ocultación de credenciales y mensajes arbitrarios; cancelación observada en
  `pg_stat_activity` y sesión reutilizable.
- 11: rollback implícito, transacción explícita fallida y COMMIT previo conservado;
  `affectedRows: null` representa conteos no confirmados en caso de error/interrupción.
- 15: reinicio real del clúster del runner; la sesión anterior guía a volver a
  conectar y una conexión nueva consulta el catálogo. No hay reconexión automática
  ni reejecución de SQL tras reiniciar.

Esta cobertura del adaptador no certifica el recorrido visual de la ventana
Tauri ni otros motores/plataformas. Resultados y límites en [VALIDATION.md](VALIDATION.md).

### Específicos por motor
| Motor | Casos adicionales |
|---|---|
| PostgreSQL | Esquemas vacíos; roles y privilegios; objetos programables; relaciones; columnas `bit`/`char`; vistas y tablas particionadas (solo lectura) |
| MySQL / MariaDB | `BIGINT UNSIGNED`, `DECIMAL(38,10)`, `DATETIME(6)`, `VARBINARY`; `root` por socket (explicar que Kubo exige usuario TCP); distinguir MySQL de MariaDB; variables de sesión y transacciones entre ejecuciones del editor |
| SQLite | Crear vs abrir; solo lectura; archivo bloqueado; `ATTACH` y `BEGIN` rechazados con explicación; copia consistente; restaurar solo a un archivo nuevo; exportar CSV legible |
| MongoDB | ObjectId, fechas y binarios preservados (Extended JSON); filtros, proyecciones y agregaciones de solo lectura; índices y validadores; sin editor SQL; respaldo con consistencia explícita |

## R08 Backups
| ID | Caso | Resultado esperado | Prueba |
|---|---|---|---|
| CU-R08-1 | Respaldar | Archivo atómico, progreso real, cancelar | `postgres_backups_roundtrip` |
| CU-R08-2 | Restaurar | Solo en base nueva confirmada; aviso si reemplaza; limpieza si falla | `postgres_backups_roundtrip` |
| CU-R08-3 | Verificar el contenido restaurado | Las filas de la base restaurada coinciden con la original | `postgres_backups_roundtrip` |
| CU-R08-4 | Sin herramientas compatibles | Mensaje que explica qué versión falta | por escribir |
| CU-R08-5 | Vista global de respaldos | Un lugar para ver, restaurar y borrar respaldos | `R08` (brecha) |

## R09 Instalación inicial tipo XAMPP (en una máquina virtual limpia)
| ID | Caso | Resultado esperado |
|---|---|---|
| CU-INS-1 | Primer arranque sin Apache, PHP ni MySQL | Un asistente ofrece disponerlos, con tamaño, origen y consentimiento | `R09` positivo con puente; nativo B2 en raíz desechable |
| CU-INS-2 | Instalar y verificar | Inicio muestra instancias propias y permite abrir Apache/PHP | native_installed_stack_roundtrip; VM limpia pendiente |
| CU-INS-3 | Sin red | Apache/PHP incluido; MySQL/PG necesitan red; permite posponer | UI explicativa implementada; prueba de red desconectada pendiente |
| CU-INS-4 | Reutilizar lo existente | Si hay XAMPP, lo usa sin modificarlo | nativo existente |
| CU-INS-5 | Desinstalar | Quita solo lo que Kubo instaló | brecha |
| CU-INS-6 | Linux sin contraseña de PostgreSQL | Kubo guía; no exige terminal | brecha |

## R10 Configuración
| ID | Caso | Resultado esperado | Prueba |
|---|---|---|---|
| CU-R10-1 | Ver y cambiar rutas, puertos y logs | Controles con validación | `R10` (brecha) |
| CU-R10-2 | Sin cuenta | Nada pide iniciar sesión | `R10 › no exige cuenta` |

## No funcionales
| ID | Caso | Prueba |
|---|---|---|
| NF-1 | Offline: ninguna petición sale de localhost | `No funcionales › opera offline` |
| NF-2 | Sin telemetría | `No funcionales › sin telemetría` |
| NF-3 | Teclado: Ctrl/Cmd+K, Tab, Escape | `No funcionales › teclado` |
| NF-4 | Servicios no expuestos a la red | Apache en `127.0.0.1` | nativo `real_*` |
| NF-5 | Sin secretos en perfiles, logs, Git o errores | unitarias de perfiles + revisión |
| NF-6 | Recuperación de fallos | `real_domains_forced_parent_exit_stops_apache` |

## Auditoría de interfaz (qué comprueba `ui-audit.spec.ts` en cada vista)
Vistas: Inicio (limpio y con servicios), Proyectos, Catálogo, Lenguajes, Herramientas, Configuración, Dominios (lista, vacío, formulario),
PostgreSQL (sin conexión, diálogo, Datos y las 8 pestañas), SQLite (inicio, archivo), MySQL (inicio, conectado), MongoDB (inicio, conectado).

1. Sin errores de página ni de consola.
2. Todo control tiene nombre accesible.
3. Sin texto de relleno (`undefined`, `NaN`, `[object`, `TODO`, plantillas sin resolver).
4. Sin cajas, filas ni títulos vacíos; sin ids duplicados.
5. Todo control deshabilitado explica por qué (tooltip, título o descripción).
6. Sin desbordamiento horizontal a 720 y 1280 px.
7. Ningún botón habilitado queda muerto (pulsarlo produce un cambio, una llamada, un diálogo o una navegación).
8. Casillas y selectores cambian de estado.
9. Coherencia: las secciones implementadas no dicen «Todavía no disponible»; el buscador no cambia de sección.

Pendiente de automatizar: orden de foco en diálogos, atrapar foco, contraste, lector de pantalla y capturas de referencia.

## Actualización de los hallazgos de interfaz — 2026-12-01

El tooltip de bases enumera los cuatro motores; dominios describe la función
existente y mantiene explícita la resolución `.test` pendiente. Escribir en el
buscador conserva la sección actual. MongoDB rechaza respuestas de perfiles que
no sean listas, muestra un error y conserva el estado previo; tres regresiones
cubren carga inicial, guardado y eliminación con `null`.

La corrida aislada anterior reprodujo tres errores de coherencia y seis vistas
con diez controles deshabilitados sin explicación. Se añadieron ayudas específicas
para columnas generadas, formularios incompletos, favoritos, historial, renombrado,
restauración y creación de roles. No se retiraron requisitos ni marcas de brecha.

Se reforzó además el chequeo de botones para registrar `pageerror` y errores
de consola durante los clics, además de verificar un efecto observable. La
corrida completa inicial dejaba pasar un error de SQLite durante un clic: el
fixture no implementaba `sqlite_save_profile` y devolvía `null`. Ahora devuelve
un perfil tipado con id, nombre, ruta y modo de lectura, igual que su contrato
real; esta corrección pertenece al puente de pruebas, no al adaptador SQLite.

La nota previa sobre el bloqueo de `postgres_workspace_roundtrip_explorer` no
corresponde al estado de esta rama: la administración usa `finish_disconnect`
cuando ya posee las compuertas y la integración completa pasó de nuevo. MariaDB
10.4.28 pasó con un datadir/base nuevos del script; no se reutilizan bases del
usuario. SQLite pasó 14 pruebas Rust con archivos temporales reales. Esto prueba
el adaptador nativo, no todos los diálogos de la ventana.

Existe evidencia previa en esta conversación de MongoDB 8.0.38 real autenticado
sobre macOS ARM64, con binario portable verificado y retirado al terminar; no se
repitió esa integración en esta tanda. La negativa de descarga de otro entorno
no invalida esa corrida ni demuestra compatibilidad de Linux. Ver [VALIDATION.md](VALIDATION.md).

`tests/native/regressions.mjs` no existe en este checkout; las referencias se han
sustituido por comandos y regresiones que sí están disponibles. Los resultados
visuales con puente simulado siguen separados de las pruebas reales de motores.

Resultados de esta revisión: 120 pruebas de componentes correctas (incluidas
las tres nuevas de perfiles MongoDB), lint/build web y build desktop debug
correctos. La corrida completa de aceptación procesó 189 casos: 181 éxitos y
8 fallos esperados de producto, sin fallos inesperados. Tras completar el
fixture SQLite y reforzar la captura de errores durante acciones se repitieron
los 27 recorridos de botones: 27 correctos, sin flakiness ni errores de consola.
Después se repitieron las otras 162 comprobaciones sobre la versión final del
fixture. Los dos informes JSON cubren 189 IDs distintos: 181 éxitos, 8 fallos
esperados, ningún fallo inesperado ni flaky.

## MCP M1 — agentes externos, 2026-12-02

Diseño aprobado en `superpowers/specs/2026-12-02-kubo-mcp-design.md`. Uso y límites
en [MCP.md](MCP.md). Las brechas de servicios/instalación continúan separadas.

| ID | Resultado requerido | Prueba |
|---|---|---|
| CU-MCP-01 | Activar, seleccionar recursos y autorizar cliente; sin tokens en UI/config | AgentSettings.test.tsx, tests de State y almacén nativo explícito |
| CU-MCP-02 | Negociar MCP antiguo/nuevo, listar herramientas y llamar sobre canal privado | protocol::tests (2025-11-25 y 2026-07-28); test-mcp.mjs con app abierta |
| CU-MCP-03 | Recursos por cliente, argumentos cerrados y revocación efectiva durante espera | mcp::tests y bridge::tests; sin reconectar perfiles |
| CU-MCP-04 | Esquema PostgreSQL real, sin defaults/expresiones/FK no compartidas; OID obsoleto rechazado | `node scripts/test-postgres.mjs --mcp` |
| CU-MCP-05 | Proponer SQL no ejecuta; abrir conserva borrador y selecciona PostgreSQL desde otro motor | integración PostgreSQL, AgentDrafts.test.tsx, tests/mcp.spec.ts |
| CU-MCP-06 | Descartar recurso caducado sin reabrirlo; propuesta expira y limpia SQL | stale_proposal y expiry_clears_sql |
| CU-MCP-07 | EOF/cancelación no acumulan sondas o queries detrás del límite | worker single-flight y postgres_mcp_roundtrip_cancelled_metadata_keeps_gate |
| CU-MCP-08 | Canal privado rechaza propietario/permisos/symlinks incorrectos y campos/marcos excesivos | bridge::tests, incluidos permisos del padre alterados después de activar |
| CU-MCP-09 | Entradas temporales de almacén seguro y ejecutable stdio real | tests `mcp_native*` ignorados por defecto; flag explícito y binario compilado |
| CU-MCP-10 | macOS ARM64/Intel y Linux/AppImage/cliente real autenticado | registrar cada corrida; los fixtures/protocolo no dan por aceptada esta matriz |

El adaptador MCP no envía datos a modelos; es el cliente externo quien recibe el
contexto concedido. Los fixtures de renderer se mantienen simulados y separados
de las pruebas nativas. Los resultados ejecutados y no ejecutados están en VALIDATION.md.

## Instalador B2 — evidencia 2026-12-04

`installer::tests::native_installed_stack_roundtrip` instala paquetes reales en
una raíz temporal con espacios; ejecuta el Controller del asistente, autentica
MySQL/PG y rechaza contraseñas incorrectas, verifica Apache/PHP, reinicia y repite
sin duplicar instancias. No usa la base personal ni 5432. La repetición puede usar
archivos cacheados, siempre comprobando tamaño/SHA256; no sustituye una prueba de
VM sin dependencias instaladas. Ver resultados exactos en VALIDATION.md.
R04/R09 de interfaz dejan de ser fallos esperados; siguen pendientes los otros
requisitos señalados con `test.fail()` y la matriz de plataformas.
