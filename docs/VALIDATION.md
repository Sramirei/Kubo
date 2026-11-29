# Reconexión segura, estructura y dominios PHP — 2026-11-29

Implementación integrada de credenciales Keychain/Secret Service con reconexión
secuencial/idempotente, editor visual de estructura y dominios Apache/PHP propios.
Ver [ADR 0006](adr/0006-secure-automatic-connections.md), [paridad](PHPMYADMIN_PARITY.md)
y [dominios](DOMAINS.md). No se declara paridad completa con phpMyAdmin.

Resultados locales del código integrado:
- `npm test`: 68 pruebas correctas en ocho archivos.
- `npm run lint`, `npm run build`, `cargo fmt --check` y `git diff --check`: correctos.
- `cargo test --locked --manifest-path src-tauri/Cargo.toml`: 37 correctas; siete
  integraciones/nativas ignoradas por defecto y ejecutadas explícitamente debajo.
- `node scripts/test-postgres.mjs`: dos integraciones correctas (CRUD/CSV y bases).
- `node scripts/test-postgres.mjs --structure`: una integración correcta de DDL,
  restricciones/FK, permisos de rol, rollback, quoting y borrados RESTRICT.
- `node scripts/test-postgres.mjs --secure-store`: una integración correcta. Autentica
  en PostgreSQL desechable, guarda credencial, desconecta, crea otro DatabaseState
  y reconecta leyendo Keychain; repetir no duplica sesiones. Limpia perfil y secreto.
- `KUBO_TEST_KEYCHAIN=1 cargo test --locked --manifest-path src-tauri/Cargo.toml native_keychain_roundtrip -- --ignored`:
  una prueba correcta de escritura/lectura/borrado de entrada propia temporal.
- `cargo test --locked --manifest-path src-tauri/Cargo.toml domains::tests::real_ -- --ignored`:
  dos smoke reales correctos con XAMPP existente, configuración Kubo y proyecto
  temporal: ejecución PHP, rutas .htaccess, bloqueo .env/Host ajeno, sesiones/temporales
  propios, warning en logs en memoria, parada/liberación de puerto y proyecto preservado.
- `cargo clippy --locked --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings`:
  correcto, sin advertencias.
- `KUBO_CHROME_CHANNEL=chrome npm run test:e2e`: 12 correctas, incluidos estructura
  visual, asistente, dominios y búsqueda sin salir de su sección, responsive 720/1280.

Las pruebas PostgreSQL usan cluster/puerto temporales distintos de 5432 y no escriben
bases personales. Las pruebas Keychain no leen ni reemplazan entradas ajenas.
Los tests unitarios de secretos usan MemoryStore y prueban compensación ante fallo
de metadata, ausencia de fallback plano y migración de perfiles antiguos.
No se almacena ni imprime ninguna contraseña del usuario como evidencia.

Las capturas [dominios](evidence/domains-browser-fixture.png) y
[estructura](evidence/structure-browser-fixture.png) son renderer con datos de prueba
explícitos. No acreditan un proyecto real del usuario. PHP y Keychain reales están
comprobados por las integraciones nativas descritas. El nuevo flujo de selección
nativa de carpeta, apertura del navegador y cierre Tauri requiere QA manual completo;
la parada está comprobada en el núcleo y conectada a RunEvent::Exit.

CI incorpora Apache/mod_php, estructura y Secret Service aislado en Linux. Sus
resultados se registran aparte; configuración no equivale a smoke Linux aprobado.
Los instaladores alpha publicados siguen siendo anteriores a estos cambios.

Pendientes explícitos: MySQL/MariaDB/SQLite/MongoDB, TLS remoto, backups SQL y
restauración, roles/privilegios y relaciones con editores visuales completos,
HTTPS/80/443 y aplicación privilegiada automática de hosts. .localhost:puerto
es funcional sin modificar hosts; .test ofrece propuesta/diff y reversión, no
aplicación automática. Falta carpeta/dominio concretos para activar una app del usuario.

Se borraron únicamente targets generados de los dos harnesses temporales completados;
se conserva target de la app abierta (aprox. 3.3 GiB), código y assets originales.

# Explorador de bases, esquemas y perfiles — 2026-11-29

Se añade jerarquía base/esquema/tabla, esquemas vacíos con USAGE, búsqueda de tablas
sin perder la vista de datos, retorno al resumen desde la ruta y menú de base,
cambio de base y operaciones Renombrar/Eliminar con confirmación por nombre.
El motor se puede desplegar; adaptadores pendientes permanecen deshabilitados.
«local host» se reconoce como alias loopback. No se habilitan conexiones remotas.

El formulario de registros usa Valor/NULL/Predeterminado sin checkboxes; conserva
la diferencia entre NULL, cadena vacía y columna omitida. Los perfiles se guardan
sin contraseña en app_config_dir; desconectar conserva perfil y eliminar conexión
lo quita. La reconexión requiere contraseña y no se ejecuta automáticamente.

Comandos y resultados locales:
- `npm test`: 53 pruebas, cinco archivos, todas correctas.
- `npm run lint` y `npm run build`: correctos.
- `cargo test --locked --manifest-path src-tauri/Cargo.toml`: 22 pruebas correctas,
  dos integraciones ignoradas por defecto y ejecutadas explícitamente a continuación.
- `node scripts/test-postgres.mjs`: dos integraciones correctas en cluster temporal,
  puerto aleatorio distinto de 5432. Comprueba cambio de base, esquema vacío,
  renombrado con comillas, borrado, protección de bases del sistema y rechazo con
  un cliente externo que sigue pudiendo ejecutar SELECT. Incluye la integración
  previa de CRUD, SQL y CSV. No se modifica el PostgreSQL personal del usuario.
- `KUBO_CHROME_CHANNEL=chrome npm run test:e2e`: nueve pruebas correctas con Chrome
  ya instalado. La ejecución inicial sin esta variable no encontró Chromium de
  Playwright; no se descargó otro navegador para ahorrar disco.
- `cargo clippy --locked --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings`,
  `cargo fmt` y `git diff --check`: correctos.

Las pruebas de perfiles verifican persistencia/relectura/borrado y rechazo de
campos password. Una regresión RED→GREEN protege perfiles recién guardados frente
a una respuesta tardía del listado inicial. La UI conserva el destino anterior si
falla el cambio de base y reconcilia las sesiones ya cerradas aunque falle el DDL.

La evidencia [explorador](evidence/database-explorer-browser-fixture.png) es un
renderer con datos artificiales explícitos «Fixture UI», no una conexión real.
La prueba real PostgreSQL está en Rust; la nueva UI nativa macOS/Linux y el diálogo
de archivos todavía requieren QA manual por plataforma. La app macOS de desarrollo
compila y sigue ejecutándose con Vite local. CI de esta revisión se comprueba aparte;
los instaladores alpha publicados no incluyen todavía esta actualización.

Se reutiliza target sin instalaciones adicionales; ocupa aproximadamente 2.9 GiB.
No se borran artefactos de la aplicación mientras permanece abierta.

# Acciones de tablas y registros — 2026-11-29

Se implementan plegado del árbol, eliminación explícita de conexiones, clic derecho
y menús accesibles de tablas/registros, selección de fila y barra de acciones con
Datos/Estructura/SQL/Insertar/Importar/Exportar/Operaciones. PostgreSQL permite
CSV completo, preview/importación atómica y renombrar/vaciar/eliminar con RESTRICT.
Ver [uso](DATABASES.md) y [ADR 0004](adr/0004-table-actions-csv.md).

Verificación local: 41 tests frontend/release; 20 tests Rust y una integración
PostgreSQL explícita con cluster desechable; ocho smoke Chrome, lint, build, fmt,
Clippy y bundle macOS ARM64. La integración cubre CSV con NULL/vacío/literal\N,
Unicode, comillas, saltos y valores mayores que la previsualización; rollback por
restricción, cabeceras inválidas, atomicidad de exportación y operaciones de tabla.
También comprueba metadatos de identificadores BY DEFAULT AS IDENTITY para que
Insertar no envíe una cadena vacía por defecto.

Las regresiones de UI cubren eliminar la conexión correcta sin borrar su base,
plegar sin perder la tabla abierta, clic derecho/teclado/foco, selección y edición,
confirmaciones, CSV, mantenimiento con SQL bloqueado, resultado confirmado aunque
falle actualizar catálogo y cancelación sin paneles vacíos. Se protege el borrador
SQL antes de reemplazarlo por una plantilla de tabla y se ignoran respuestas de
catálogo obsoletas después de eliminar/cambiar conexiones.

[Captura de interfaz con fixture de navegador](evidence/database-actions-browser-fixture.png):
es un renderer con bridge de prueba, no una conexión nativa ni datos del usuario.
Se verifica el layout con datos a 720, 1280 y 1580 px. El smoke nativo Linux se
amplió para probar plegado, menú de tabla, inserción con identidad, importación CSV
y retirada de conexión sobre PostgreSQL temporal. El job Linux del
[run 46268901267](https://github.com/Sramirei/Kubo/actions/runs/46268901267) pasó
con código 4c49716; también pasaron web y macOS ARM64, con Intel aún en curso al
registrar esta evidencia. [Captura nativa de acciones](evidence/native-actions-linux-4c49716.png).
Un ajuste posterior de UI evita errores de catálogo obsoletos al quitar una
conexión; tiene una prueba RED→GREEN y suites locales verdes. El diálogo OS de Guardar/Cancelar requiere prueba manual por escritorio;
las pruebas aisladas verifican la escritura y publicación del CSV. No se modifica
la base personal del propietario durante esta validación.

Disco: se conservaron perfiles compactos y no se instaló software del sistema.
Las nuevas bibliotecas de diálogo/CSV llevan target a aproximadamente 2,8 GB;
el espacio disponible observado se mantiene en 8,6 GiB. No se limpiaron archivos
ajenos, instaladores ni datos.

---

# Administrador PostgreSQL — primera vertical

2026-11-28: diseño/mockup aprobados. Se implementan sesiones locales, catálogo de
tablas/vistas, estructura, consulta paginada, CRUD visual con identidad/concurrencia
y editor SQL con resultados múltiples, transacciones, timeout y cancelación por
ejecución. Las credenciales no se persisten. Ver [uso y límites](DATABASES.md).

Pruebas locales: 24 tests frontend/release; 18 tests Rust generales más una prueba
de integración PostgreSQL explícita con cluster privado temporal (no usa el
servidor personal). Cuatro smoke Chrome; lint, build, fmt, Clippy y compilación
nativa macOS ARM64. CI de código: https://github.com/Sramirei/Kubo/actions/runs/46210887343.
El job Linux completó integración PostgreSQL, compilación y smoke nativo de
conexión, tabla, guardado y SQL. [Captura de la fixture](evidence/native-databases-linux-0929597.png).
La captura corresponde al código 0929597 y PostgreSQL 14.25 de Ubuntu, no a una
base del propietario. En este Mac el motor observado es PostgreSQL 18.6.

La integración cubre CRUD, conflicto xmin, ausencia de PK, comillas en nombres,
números exactos, NULL, paginación con PK compuesta/particiones, varios resultados,
error parcial, separación de transacciones, rollback, timeout y cancelación real.
Las regresiones de revisión verifican que dos filas con igual ctid y distinto
tableoid no compartan los valores del editor, que los borradores SQL no crucen
conexiones y que una cancelación antigua no aborte una ejecución nueva.

Se abrió la app empaquetada en este Mac y se observó la conexión de QA temporal y
el espacio de trabajo real. Por petición explícita del propietario se autenticó
contra su base local usando el mismo núcleo y se contaron 25 tablas/vistas, sin
modificar datos ni guardar credenciales. La conexión y árbol también se observaron
en la ventana nativa. No se publican nombres de tablas, credenciales ni capturas
de esa base. El CRUD sobre datos del propietario no se usa como prueba.

La automatización de entrada de la herramienta de escritorio devolvió errores
intermitentes y reinició su sesión; no se presenta como un recorrido Mac completo
automatizado. Linux tiene smoke de IPC/UI contra un cluster desechable en CI.

La revisión independiente encontró cinco problemas (identidad React en particiones,
borradores SQL globales, cancelación tardía, cambio de conexión durante operación,
orden parcial de páginas). Se añadió además una regresión de reapertura de
la misma fila tras descartar cambios: el inspector recibe una identidad de edición
nueva y recupera sus valores originales. Se reprodujeron y corrigieron los relevantes con
regresiones y suites verdes. No se hicieron cambios en instalaciones PostgreSQL
externas ni se inició/detuvo el servidor personal.

Disco: se inventarió target de 8,9 GB y 2,3 GiB disponibles. Cargo clean eliminó
9,5 GiB de artefactos regenerables; no código ni instaladores. Con perfiles
dev/test sin debug ni incremental, target recompilado ronda 1,4 GB y hay 8,9 GiB
libres. El tamaño variará con builds futuros; `npm run clean:build` limpia solo
el target de este checkout. Las cachés compartidas y dist-release se conservan.

Otros motores, respaldos, perfiles persistentes y administración avanzada siguen
pendientes. Los instaladores publicados alpha.1 conservan el código anterior.

---

# Inicio — solo instalaciones confirmadas

2026-11-28: Inicio oculta herramientas no encontradas o sin verificar, y conserva
las detectadas aunque no respondan en un puerto. Herramientas mantiene el informe
completo. Se añade estado vacío de instalaciones, separado de búsqueda sin resultados.

Pasaron 14 pruebas frontend/release, cuatro smoke Chrome, lint y build. Las
regresiones cubren herramientas ausentes y sin verificar, instalaciones sin puerto
activo, búsquedas y actualización del estado vacío al detectar una instalación.
El diagnóstico real de este Mac devolvió seis instalaciones detectadas (Apache,
PHP, MySQL/MariaDB, PostgreSQL, Node.js y Python) y MongoDB no encontrado. Se
verificó esa salida del núcleo y la selección mediante pruebas de UI; no se
presenta como una nueva revisión visual del WebView nativo.

Se adapta el smoke nativo Linux al Inicio filtrado y se conserva la comprobación
del informe completo en Herramientas. Su sintaxis pasa `node --check`; la ejecución
de ese smoke corresponde a CI Linux, no a este Mac. Los instaladores publicados
no se reemplazan con este cambio.

---

# Actualización de interfaz — sin publicar

2026-11-28: se eliminan los textos decorativos, los subtítulos, las etiquetas de
fase, el indicador Local y los pies promocionales. Se mantienen los datos, las
instrucciones y los estados de carga, error y disponibilidad. Navegación, búsqueda,
acciones y detalles de diagnóstico incorporan tooltips con mouse, foco y Escape.
No hay dependencias nuevas ni cambios al núcleo Rust.

Verificación local: 12 pruebas frontend/release, ESLint y build correctos; cuatro
smoke en Chrome pasan. Se verifican navegación, búsqueda, disclosure nativo de
`details`, ayuda de controles deshabilitados, permanencia al pasar el mouse sobre
el tooltip, cierre con Escape y una sola ayuda visible. Sin desbordamiento
horizontal a 720 y 1280 px; tooltip dentro del viewport compacto.
[Captura de ayuda contextual](evidence/interface-tooltip-720.png): vista web sin
IPC, que muestra correctamente el aviso de diagnóstico no disponible. No es
evidencia de diagnóstico nativo ni de ejecución en Linux.

Los instaladores publicados v0.1.0-alpha.1 conservan el código b541bcf; esta
actualización se prueba desde el código fuente y no sustituye esos binarios.

---

# Estado actual — ampliación de instalaciones existentes

2026-11-28: raíz consolidada, MIT confirmada y archivos ocultos Git/CI restaurados.
La auditoría de alcance actual está en FUNCTIONAL_AUDIT.md. Las secciones históricas
posteriores describen etapas anteriores y no deben leerse como el estado actual.

Verificado en este Mac con el ejecutable real: Node/NVM 22.23.2, Apache/XAMPP
2.4.56, PHP/XAMPP 8.2.4, MariaDB/XAMPP 10.4.28 y PostgreSQL/instalador 18.6.
PostgreSQL acepta conexiones en 127.0.0.1:5432. No se leyeron datos ni credenciales.
La exportación de prueba se guarda fuera del repo en /tmp y no se publica.

Pasaron 10 pruebas frontend/release, 16 pruebas Rust y 3 smoke Chrome.
Lint, build y Clippy pasan. La regresión Rosetta se reprodujo antes de ampliar
el timeout XAMPP/macOS a 12 segundos; las sondas se ejecutan en paralelo.
La UI nativa actual se abrió desde la raíz consolidada: seis herramientas
detectadas, versiones y proveedores correctos, tres runtimes y alternativas NVM.
Se recorrieron las ocho secciones y se verificó MIT en Configuración. La primera
sonda PostgreSQL de un segundo no respondió; actualizar confirmó accepting. Se
amplió readiness a tres segundos con timeout de proceso de cinco segundos.
La CI b541bcf verificó Ubuntu 22.04 x86_64 con WebView real, diagnóstico IPC,
búsqueda de Node y marca. Tras habilitar TAURI_WEBVIEW_AUTOMATION sólo para el
driver, el smoke pasó. Fuente: run 46185138130, job native-linux-x64.
Captura preservada: [Linux nativo](evidence/native-linux-b541bcf.png). El runner
tenía Node 22.23.5; el Mac del usuario tiene 22.23.2. Son evidencias distintas.
La matriz completa del run 46185138130 pasó: web-checks, native-macos-arm64,
native-macos-intel y native-linux-x64. En macOS se verifica compilación/tests;
el smoke UI manual corresponde a este Mac ARM64 y el automatizado a Ubuntu.
Prepare installers, run 46185138948, también finalizó correctamente. Generó
DMG ARM64, DMG Intel, DEB, RPM y AppImage Linux x86_64, más SHA256SUMS.txt.
El release v0.1.0-alpha.1 se publicó como prerelease el 28 de noviembre de 2026,
con commit b541bcf, por solicitud del propietario.
Descarga pública: https://github.com/Sramirei/Kubo/releases/tag/v0.1.0-alpha.1.
La CI verificó los archivos antes de subirlos; una verificación adicional comparó
los cinco digests SHA-256 de la API de release con el manifiesto adjunto, y el hash
del propio manifiesto. Todos coinciden. Ver [inventario](evidence/release-v0.1.0-alpha.1.json).
No equivale a instalación física en todas las distros o todos los macOS. Los
paquetes macOS no tienen Developer ID/notarización. El DMG local actualizado
ARM64 también pasó hdiutil verify; su hash difiere del build de CI por metadatos
de empaquetado, por lo que no se afirma reproducibilidad bit a bit.
Fuente: https://github.com/Sramirei/Kubo/actions/runs/46185138130

---

# Evidencia de la primera entrega

El registro inicial que sigue se conserva como evidencia histórica; las ampliaciones
de marca, repositorio y distribución se detallan al final.

Fecha: 2026-11-28, America/Bogota. Host: macOS 26.4.1 ARM64.
Node 22.23.2, npm 10.9.8, Rust/Cargo 1.100.1, Tauri 2.13.0.

## Documentación y diseños
Leídos AGENTS.md, README.md, skills-lock.json de la carpeta padre y todos los
documentos iniciales de docs/. PNG inspeccionado y HTML original renderizado en
Chrome: ocho secciones y cinco tarjetas de servicios simulados. Sólo hay un PNG.
El código nuevo usa Kubo; los originales HTML/PNG permanecen intactos.

## Frontend
- `npm install ... --save-exact`: dependencias locales, lockfile generado;
  auditoría de instalación sin vulnerabilidades.
- `npm test`: 7 pruebas pasan. Cubren carga sin muestras, error/reintento,
  eliminación de datos obsoletos, búsqueda vacía, navegación y semántica de puertos.
- `npm run lint`: pasa, cero warnings.
- `npm run build`: pasa (TypeScript + Vite). JS 239.19 kB, gzip 75.40 kB;
  CSS 9.58 kB, gzip 2.87 kB en la ejecución registrada.
- `KUBO_CHROME_CHANNEL=chrome npm run test:e2e`: 3 smoke pasan en Chrome real:
  navegación/búsqueda, ausencia de datos de escritorio en web, viewport 720 y 1280
  sin desbordamiento horizontal. Cero errores de página en el flujo de navegación.
- `npm audit --omit=dev`: cero vulnerabilidades conocidas en la ejecución registrada.

Las capturas web se generan en `test-results/`, ignorado por Git. Se inspeccionaron
el original renderizado y la pantalla nueva a 1280 px. No son evidencia de Linux.

## Núcleo y aplicación macOS
Rustup se instaló con autorización explícita del usuario, sin sudo y con
`--no-modify-path --profile minimal`. Binario oficial de static.rust-lang.org
verificado contra su SHA-256 antes de ejecutarse. Rustfmt y Clippy instalados
como componentes de ese toolchain. No se modificaron perfiles de shell.

- `cargo fmt --manifest-path src-tauri/Cargo.toml`: aplicado.
- `cargo clippy --locked --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings`:
  pasa tras quitar cuatro clones innecesarios de fixtures en las pruebas.
- `cargo test --locked --manifest-path src-tauri/Cargo.toml`: 8 pruebas pasan.
  Incluyen sockets loopback reales, cierre de puerto, ejecutabilidad sin ejecutar
  el archivo, directorios, rutas relativas y ausencia de afirmaciones de versión/salud.
- `npm run desktop:build -- --debug --ci`: ejecutable nativo generado.
- `npm run tauri -- build --debug --bundles app --ci`: bundle macOS debug generado,
  29.63 MiB, en `src-tauri/target/debug/bundle/macos/Kubo.app`.
- `npm run tauri -- info`: detecta toolchain, Xcode y dependencias correctamente.

Smoke por UI nativa usando Computer Use sobre Kubo.app, servido desde
`tauri://localhost/`, sin servidor Vite:
- La ventana muestra siete herramientas; Apache, Node.js y Python detectados.
- Puerto 5432 abierto y ejecutable PostgreSQL no encontrado en rutas revisadas;
  la UI conserva «Estado del servicio desconocido» y explica el límite.
- Detalle desplegable, búsqueda ⌘K por `node`, Escape, navegación a Catálogo y
  regreso al inicio comprobados mediante el árbol de accesibilidad.
- Actualizar diagnóstico funciona: hora visible actualizada de 09:39 a 09:40.
- Iniciar todo/Detener todo permanecen deshabilitados; no se operaron procesos externos.

## Problemas encontrados y resueltos
- Playwright no tenía Chromium descargado: se usó Chrome instalado sin instalar otro navegador.
- Encabezado duplicado en pantalla futura: se retiró la repetición y pasó la prueba.
- Lint de React señaló el patrón de carga en efecto: se simplificó a un ciclo de
  Promise con cancelación de resultados tardíos; pruebas y lint pasan.
- Rustup requiere llamarse `rustup-init`: se corrigió el nombre antes de instalar.
- Una invocación npm sin separador consumió flags de empaquetado: la invocación
  documentada usa `npm run tauri -- build ...` y produjo el bundle correcto.
- Computer Use no reconoce un ejecutable sin bundle: se generó y abrió Kubo.app.
  Una captura de navegación dio error ScreenCaptureKit; el árbol posterior confirmó
  que la navegación sí se completó. No se eludieron permisos.

## Pendiente y límites
- CI macOS/Ubuntu está escrita, sin remoto ni ejecución en GitHub. Linux, Intel,
  otras distros/arquitecturas y mínimos de SO no están certificados.
- Bundle debug local, sin firma de distribución/notarización, DMG/DEB/RPM/AppImage.
- R01 parcial: versiones, identidad del proceso y salud requieren una fase posterior.
  No se etiqueta «detenido» por una conexión rechazada ni «activo» por un puerto abierto.
- No hay instalación, control de procesos, proyectos persistentes, dominios, cliente
  de bases de datos o backups reales todavía. Las pantallas futuras lo explican.
- Tema claro/sistema, revisión completa con lector de pantalla y ampliación de texto
  siguen pendientes. Contraste base calculado sobre #292c31: texto 12.10:1,
  secundario 7.08:1, acento 7.06:1, advertencia 8.63:1; no equivale a auditoría WCAG completa.
- Licencia MIT pendiente de titular y texto final. No hay publicación ni remoto.

La fundación y el smoke nativo macOS están verificados. La aceptación
multiplataforma de la fase 1 permanece abierta hasta ejecutar el smoke Linux.

## Ampliación: marca, comunidad y distribución
- Integrados los siete PNG proporcionados después de la revisión inicial. Los
  originales se copiaron con SHA-256 idéntico; fuentes y mapeo en assets/brand/.
- Marca real en sidebar/footer, favicon SVG/ICO/PNG, apple-touch-icon, ICNS y PNG
  nativos. No se generó una nueva identidad. Sharp sólo convierte y escala.
- Alpha alineada en 0.1.0-alpha.1 en manifiestos npm, Rust y Tauri.
- Tests frontend (7), smoke Chrome (3), build, lint, tests Rust (8), fmt y Clippy
  repetidos tras integrar la marca: pasan. Smoke web incluye imagen y favicon cargados.
- Build release ARM64 compilado y abierto como app macOS; logo real, tema oscuro
  de ventana y diagnóstico IPC observados desde tauri://localhost/.
- Se prepararon CI macOS ARM64/Intel y Linux, smoke WebView Linux y workflow de
  instaladores con checksums y borrador de release. No confundir preparación con ejecución.
- Repositorio remoto agregado: https://github.com/Sramirei/Kubo. Historial main
  preservado; no se reemplazó ni se hizo force-push.
- API verificó squash sin auto-merge, eliminación de ramas integradas, token CI de
  lectura sin aprobación de PR, aprobación de workflows externos y reporte privado
  de vulnerabilidades habilitado. Protección de main: ver REPOSITORY_SETUP.md.
- El empaquetado local DMG intentó embellecer Finder por AppleScript y quedó
  esperando. Se canceló esa operación propia y se reintentó con CI=true, que omite
  la decoración de Finder según Tauri. No se otorgaron permisos de Automatización.

Los resultados remotos y de instaladores se incorporarán después de verificar
las ejecuciones; licencia/publicación siguen supeditadas a la confirmación solicitada.

### Instalador local y prueba de selección de artefactos
`CI=true npm run tauri -- build --ci` generó Kubo.app release ARM64 (11.40 MiB) y
Kubo_0.1.0-alpha.1_aarch64.dmg (5.42 MiB). `hdiutil verify` validó el checksum del
DMG; `lipo -archs` confirmó arm64 y Info.plist referencia icon.icns.
El icono Apple Touch se comprobó como RGB de 180 px sin canal alfa.
La recolección inicial encontró una imagen temporal rw.* de un intento interrumpido.
Se añadió una prueba que reprodujo el fallo; el recolector ahora usa sólo carpetas
finales de formato y elimina salidas generadas obsoletas. Suite actual: 8 pruebas
frontend/release y 8 Rust, más 3 smoke web (19 automatizadas en total).
`node scripts/collect-installers.mjs` conserva un único DMG válido para este host.
Los hashes de descarga están en dist-release/, ignorado por Git. No se ha copiado
Kubo a /Applications ni se ha publicado una release.
