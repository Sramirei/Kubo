# Integración de dominios detectados — 2026-12-07

## Publicación verificada 0.3.0-alpha.3 — 2026-12-11

[Release pública](https://github.com/Sramirei/Kubo/releases/tag/v0.3.0-alpha.3) y
[Packages público asociado a Kubo](https://github.com/Sramirei/Kubo/pkgs/container/kubo-installers).
[Registro verificable](evidence/release-v0.3.0-alpha.3.json).

- Build inmutable: `09ff0b915c4c826c9a96ec2f2a2f507e4ae258a6`.
  Los nueve jobs de construcción/aceptación del [run original](https://github.com/Sramirei/Kubo/actions/runs/48191771185)
  pasaron; su publicador falló porque la acción de ORAS no incluía la versión elegida.
- El [publicador corregido](https://github.com/Sramirei/Kubo/actions/runs/48888224284)
  pasó en `cbcaaa7aac782ee4fbd007cdaaa733c9bbd96cfb`: ORAS 1.3.1 fijado,
  verificación del borrador/commit/versión/ascendencia/gates, publicación OCI y
  descarga de sus seis archivos para comparar hashes. No reconstruyó los instaladores.
- Se descargaron sin autenticación los tres instaladores desde Releases y los
  seis archivos originales desde GHCR; hashes, tamaños, metadatos y commit del tag
  correctos. El digest es `sha256:c94dc8e6314c6b3f5c11027c53c61b5cfebc8af75f73c6d4f8f4f10a6a35a6c3`.
  `PACKAGES.json` identifica los archivos y `RECOVERY.json` separa build y publicador.
- `hdiutil verify` confirmó el DMG original. La distribución sigue sin firma/notarización.
- [CI del PR de corrección](https://github.com/Sramirei/Kubo/actions/runs/48830776008):
  macOS ARM/Intel y Linux correctos; 169 tests de interfaz, 25 de scripts, lint,
  build y 214 casos Playwright conformes a expectativas. Cuatro casos usan `test.fail()`:
  alcance completo de servicios, catálogo ampliable de runtimes, respaldos globales
  y edición global de rutas/puertos. Siguen siendo brechas de producto.
- Linux ejecutó PostgreSQL desechable, estructura, MCP/almacén nativo y reconexión,
  Apache/PHP, 14 casos de runtimes y un plan MCP aprobado con Vite/Apache reales,
  instalación inicial, servicios propios y supervisor compilado. Las pruebas web
  con IPC simulado no se presentan como evidencia de esos adaptadores nativos.
- [CI Windows del PR](https://github.com/Sramirei/Kubo/actions/runs/48830775426) correcto:
  credencial temporal nativa, compilación NSIS y aceptación instalada.
  El [EXE exacto del release](https://github.com/Sramirei/Kubo/actions/runs/48830789912)
  pasó además instalación Unicode, diagnóstico, controles React visibles, cierre
  normal y desinstalación conservando datos SIN flags de depuración.
  [Resultado](evidence/windows-v0.3.0-alpha.3.json) · [Captura](evidence/windows-v0.3.0-alpha.3.png).
  El SHA del harness se distingue del build original y del hash del EXE.

En intentos anteriores Windows hubo sondas lentas y WebView vacío, sin causa
establecida. Los pases posteriores no demuestran un arreglo de producto ni
certifican Windows 11 físico. La aceptación completa de MCP M2 en la ventana
empaquetada con cuentas reales de Codex/Claude y permisos de macOS sigue pendiente.
Esta publicación es alpha, no una declaración de estabilidad o paridad universal.

Las secciones siguientes conservan evidencia histórica; no sustituyen este estado.

Rama `fixed/detected-domains-integration`, basada en la candidata de publicación.
Recupera `feat/detect-local-domains` sin sustituir los instaladores públicos.

- Rust 1.100.1: se corrige el formato pendiente y el reexport sin uso; tests y
  Clippy estricto ejecutados realmente en macOS ARM64. El registro del 6 de
  diciembre al final de este archivo corresponde al entorno anterior sin Rust.
  Resultado final: `cargo test --locked --lib`: 126 correctas y 40 ignoradas;
  `cargo test domains:: -- --include-ignored`: 36 correctas en este Mac,
  incluidas integraciones Apache/PHP con proyectos temporales, rutas, protecciones
  de acceso y cierre forzado. No equivale al detector en ventana nativa.
- La detección de lectura se inicia y puede repetirse aunque falle el registro de
  dominios propios. Regresión frontend observada fallar y pasar tras la corrección.
- Configuración Valet/Herd limitada a 1 MiB; si excede el límite o es inválida,
  se omite con aviso en lugar de asumir valores. Regresión observada fallar/pasar.
- Los directorios se enumeran con presupuesto antes de ordenar y el mapa retiene
  como máximo 500 dominios. `hosts` se procesa incrementalmente, omitiendo ruido
  antes de gastar ese presupuesto. Los límites generan avisos. Las regresiones
  verifican el tamaño intermedio, el consumo del iterador y el aviso de truncado,
  no solo la longitud de la respuesta final.
- Frontend: 147 correctas. En una ejecución completa falló la prueba de resolución
  al buscar el botón antes de abrirse el diálogo; se espera el control accesible
  y habilitado. La suite completa posterior pasó.
- La primera CI completa encontró dos avisos idénticos al abrir Dominios desde la
  vista web sin IPC. Se reproduce con una prueba nueva; se presenta una sola alerta
  cuando ambos errores coinciden y se conservan los errores distintos por sección.
- Chrome: tres casos correctos: origen/importación/edición y anchos de 720/1280px.
  Son fixtures IPC del renderer, sin Apache ni escritura real en hosts. La captura
  se inspeccionó; se completó el fixture del asistente para no mostrar un error
  ajeno al flujo. Lint y build correctos.
- Revisión independiente: se corrigió el hallazgo de presupuestos intermedios.
  Pendientes menores: avisar discrepancias de carpeta/puerto entre fuentes y
  ampliar pruebas nativas de actualización sin depender de proveedor disponible.

Falta aceptación de ubicaciones reales MAMP/Herd/Laragon y ventana nativa del
detector. Los tests de parser usan archivos temporales. No se modificaron hosts,
configuraciones ajenas ni proyectos del usuario.

# Cierre de fallos de publicación — 2026-12-07

Rama `fixed/release-readiness`, candidata 0.3.0-alpha.2. Se conserva el tag del
intento 0.3.0-alpha.1, que no llegó a publicarse.

Diagnóstico del workflow 47721012541: Windows falla en Clippy por dos funciones
exclusivas de Unix; Linux completó la instalación y parada de Web/MySQL/PG y falló
después, al borrar el árbol temporal con `ENOTEMPTY`. El smoke enviaba SIGTERM al
driver sin esperar su cierre. Se espera `close`, se acota una terminación forzada
y se reintenta el borrado exclusivamente del árbol temporal propio.

Verificación local macOS ARM64:
- Regresión con proceso Node real: la limpieza anterior borra antes de la última
  escritura de cierre; con la corrección se completa la escritura antes de borrar.
- Tres regresiones del helper: cierre con escritura tardía, proceso ya cerrado y
  proceso que ignora SIGTERM. Todas correctas.
- `npm test`: 143 correctas; `node --test scripts/tests/*.test.mjs`: 20 correctas.
- `npm run lint`, `npm run build`, `cargo fmt --check`: correctos.
- `cargo test --locked --lib`: 115 correctas, 40 ignoradas.
- `cargo clippy --locked --all-targets -- -D warnings`: correcto.
- Revisión independiente del diff: sin hallazgos; confirma que la aceptación de
  descendientes WebKit e instaladores debe realizarse en los runners nativos.

El workflow permite comprobar una candidata en rama sin crear una release ni
reservar su tag. Solo `main` y tags alcanzan el job de publicación.
La primera ejecución detectó una colisión de concurrencia: el preview Windows
del PR cancelaba el job Windows reutilizado por Prepare installers sobre la misma
rama. Se incluye el workflow llamador en el grupo para aislar ambas ejecuciones.

Las pruebas Rust usan el toolchain 1.100.1 y el target local existente; no ejecutan
los casos ignorados ni operan las bases personales. La compilación Windows y el
smoke WebKit Linux requieren resultados nuevos en CI; los resultados locales no
certifican esos instaladores. La publicación sigue pendiente de esos gates.

# 0.3.0-alpha.1: cierre de auditoría — 2026-12-05

Entorno: Ubuntu 24.04 en la nube. Rust 1.97 con `--ignore-rust-version` (el
proyecto fija 1.100.1, que valida la CI).

| Comprobación | Resultado |
|---|---|
| `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` | Correctos |
| `cargo test --lib` como usuario sin privilegios | 115 correctos, 40 ignorados |
| `cargo test domains:: -- --include-ignored` con Apache, mod_php y PHP-FPM 8.3 | 25 correctos |
| `scripts/test-mysql.mjs` con MariaDB 10.11.14 desechable | 2 correctos |
| Playwright, suite completa | 209 correctos (incluye brechas marcadas `test.fail`) |
| Aplicación nativa (depuración) en Xvfb con WebKitWebDriver | Recorrido manual automatizado: proyecto, dominio `tienda.localhost` en **PHP listo**, tabla y usuarios MariaDB, Configuración; capturas en `docs/img/` |

No probado aquí: macOS, Windows, diálogos de autorización, `/etc/hosts` real,
instaladores de esta versión (los construye y acepta el workflow de publicación),
firma y notarización. Los valores PHP por dominio se verificaron en un sitio real
solo con mod_php.

# Windows publicado — 2026-12-05

**[v0.2.0-alpha.2 — Windows preview](https://github.com/Sramirei/Kubo/releases/tag/v0.2.0-alpha.2)**
publicada por solicitud del propietario para ofrecer el instalador como los demás.
Distribuye Windows únicamente; conserva las descargas macOS/Linux 0.2.0-alpha.1.

- [CI Windows de esta versión](https://github.com/Sramirei/Kubo/actions/runs/47549406438):
  correcta, con tests, clippy, credenciales, NSIS e instalación/diagnóstico/ventana/
  cierre/desinstalación preservando datos en Windows Server 2022.
- Tag y `BUILD.json`: `56a13ce7d3c246ca2933252a5b38e7fe8f86d3bd`.
- `Kubo_0.2.0-alpha.2_x64-setup.exe`: 11,042,954 bytes,
  SHA256 `99ef6c13c6276ca62e2c1caf7b23c798fae6bfd692221e916ac47c52e97d7da9`.
- Cuatro adjuntos: EXE, `SHA256SUMS.txt`, `BUILD.json` y `ACCEPTANCE-windows.json`.
  Verificados tamaño/digest de cada adjunto antes de publicar y descarga anónima
  del EXE después de publicar; su SHA256 vuelve a coincidir.
- Se compararon commit, nombres, tamaños, digests y fechas de actualización de
  todos los adjuntos de 0.2.0-alpha.1 antes/después: idénticos.
- Verificación local de versión: 102 tests Rust/38 ignorados, fmt, clippy estricto,
  135 tests web, lint/build y nueve tests de scripts. La primera pasada web falló
  en `returns to data if a new connection is cancelled after leaving insert`;
  al repetir su suite completa (37 tests) y luego los 135 tests, ambas pasaron
  sin cambiar el formulario. Se conserva como resultado intermitente observado,
  no como un defecto que esta entrega haya corregido.

[Registro de publicación](evidence/release-v0.2.0-alpha.2-windows.json).
Los registros siguientes son la preparación y aceptación previa del mismo port.
Se mantienen los límites: preview sin firma, Windows 11 real/usuario no administrador,
seguridad NTFS, servidores propios, dominios y MCP Windows pendientes.

# Instalador Windows — 2026-12-05

Alcance aprobado: añadir Windows sin sustituir macOS/Linux. Rama
`fixed/windows-installer`, [ADR 0014](adr/0014-windows-installer.md).

## Regresiones verificadas

[CI general sobre d3df3db](https://github.com/Sramirei/Kubo/actions/runs/47543641233):
**correcta** en Linux x64, macOS ARM, macOS Intel y web.

- Web: 135 tests unitarios, lint, build y 210 tests e2e correctos en Chrome.
- Ambos macOS: 101 tests nativos correctos/38 ignorados, fmt, clippy estricto y
  build de escritorio. ARM también empaquetó la app y pasó el roundtrip real del
  asistente inicial contra instancias desechables.
- Linux: tests nativos, integraciones PostgreSQL, estructura, permisos MCP,
  ciclo de vida Apache/PHP, Secret Service/reconexión, build, aceptación del stack
  instalado, instancias propias, cliente MCP independiente y smoke WebKit nativo.
- Local macOS: además, nueve tests de scripts correctos y build de escritorio debug.

Los workflows y configuraciones macOS/Linux y el verificador de releases públicas
no cambiaron. `relativeRpath` ahora usa semántica POSIX de forma explícita incluso
al ejecutar sus tests desde Windows; sus resultados Linux/macOS se conservan.

## Windows: instalador de preview aceptado en runner nativo

[Ejecución 0259df2](https://github.com/Sramirei/Kubo/actions/runs/47546698140):
**correcta**. Evidencia persistida en
[windows-preview-0259df2.json](evidence/windows-preview-0259df2.json).

- 74 tests Rust correctos/24 ignorados, nueve tests de scripts, fmt, clippy
  estricto y una credencial temporal real guardada/leída/eliminada.
- NSIS generado, binario de release y binario instalado diagnosticados realmente.
  Node 22.23.5, PHP 8.5.13, MySQL 8.4.13, PostgreSQL 14.25, MongoDB 7.0.48 y
  Python 3.12.10 detectados con versión. Apache no estaba instalado en el runner.
- Instalación silenciosa por usuario en ruta temporal con espacios y `José`;
  ventana nativa con título Kubo, cierre normal, desinstalación y conservación del
  marcador de datos de prueba: correctos. No se certifica interacción completa
  con el renderer ni un equipo Windows 11 por comprobar una ventana en Server 2022.
- Archivo `Kubo_0.2.0-alpha.1_x64-setup.exe`, 11,046,425 bytes.
  SHA256 `a6b4f6b406f231c46d2820840d59b413b41a7f08777d335610e94b38791a4785`.
  Descargado y verificado de nuevo localmente contra el manifiesto de Actions.
- Preview sin firma y sin servidores incluidos; `BUILD-windows.json` identifica
  commit, ejecución y alcance. No se adjuntó a ninguna release pública.

La sonda de versiones Windows permite 8s para el arranque de binarios y DLLs;
el plazo 1.5s inicial fallaba con varios proveedores reales. El nuevo test
rojo/verde conserva 1500ms en macOS/Linux y 12s para XAMPP/macOS. El código posterior
a la matriz de regresión solo añade ese presupuesto Windows y sus diagnósticos;
la suite local final tiene 102 tests correctos/38 ignorados y clippy/lint correctos.

## Investigación previa conservada

[Ejecución d3df3db](https://github.com/Sramirei/Kubo/actions/runs/47543641284):
73 tests nativos correctos/24 ignorados, fmt, clippy sin advertencias y roundtrip
real de una credencial temporal en Credential Manager. Build MSVC optimizado y
NSIS x64 generados (10.57 MiB). La prueba del ejecutable de release detectó Node
pero no pudo verificar su versión. El informe posterior de `47545045223` mostró
también PHP/MySQL/MongoDB afectados por el plazo de versión inicial. Se corrigió
el presupuesto Windows y se volvió a probar el instalador completo; el resultado
final correcto es `47546698140`, descrito arriba.

La prueba Unix de puerto cerrado se conserva. Windows admite Unknown cuando la
sonda de 180ms no confirma rechazo; nunca convierte timeout en Closed ni lo usa
para afirmar que un servicio está detenido. Los tests Windows también comprueban
puertos abiertos reales, timeout de procesos, herencia de canales, rutas Unicode,
comillas, SQLite real y rechazo de gestores pendientes sin crear directorios.

## Pendientes y alcance

Windows 11 real (incluido usuario sin privilegios), validación visual/interacción,
actualizaciones, firma y pruebas completas de seguridad de archivos NTFS siguen
pendientes. SQLite tiene pruebas funcionales con archivos temporales; no se infiere
paridad de permisos, enlaces o identidad de archivos con Unix. No se probaron
servidores PostgreSQL/MySQL/MongoDB reales ni sus respaldos desde Windows.

Servicios propios, preparación de Apache/PHP/MySQL/PostgreSQL, dominios y puente
MCP Windows se rechazan explícitamente. La publicación 0.2.0-alpha.1 y sus adjuntos
DMG/DEB siguen intactos. No se instalaron toolchains del sistema ni se tocaron
bases personales en el Mac del propietario.

# Publicación verificada — 2026-12-04

**[v0.2.0-alpha.1 publicada para testers](https://github.com/Sramirei/Kubo/releases/tag/v0.2.0-alpha.1)**,
marcada como prerelease. Tag, BUILD.json y main al integrar la aplicación apuntan
al commit `3ff35c8c9392e0ddc7ec6e9ba42e29e828123405`. Este registro posterior es
solo documental y no mueve el tag ni sustituye los instaladores.

- [CI general](https://github.com/Sramirei/Kubo/actions/runs/47391449751): correcta
  en web, macOS ARM64/Intel y Linux x64; lint, build, Clippy y pruebas pertinentes.
  135 pruebas UI pasan. Playwright informa 210 resultados esperados: 204 positivos
  y 6 casos `test.fail` que documentan brechas, no funcionalidades aceptadas.
- [Publicación](https://github.com/Sramirei/Kubo/actions/runs/47391586990): correcta.
  Linux ejecutó 99 pruebas Rust, integración real SQL/HTTP y primera apertura
  WebKit; el DEB optimizado se instaló y probó en runners nuevos Ubuntu22.04 y24.04.
  macOS pasó aceptación nativa contra el ejecutable optimizado dentro de Kubo.app.
  Las pruebas opt-in no ejecutadas por la suite general no se cuentan como aprobadas.
- El primer intento de publicación no consiguió runner macOS; se reintentaron
  únicamente los jobs fallidos. No se omitió ninguna validación para publicar.
- Se descargaron los cuatro adjuntos finales del borrador: DEB, DMG,
  SHA256SUMS.txt y BUILD.json. `shasum -a 256 -c SHA256SUMS.txt` pasó para ambos
  instaladores; `hdiutil verify` confirmó el DMG válido. Tras publicar, la API
  confirmó prerelease pública con cuatro adjuntos completos y se resolvió el tag
  al mismo commit del BUILD.json.
- PR #1 integrada; el propietario utilizó su excepción administrativa de revisión.
  Hubo revisión técnica independiente por agente; no se declara aprobación humana adicional.

SHA256 finales:

```text
783a5cf0b52d6b24e687f90c9cb5cd1eb8934cb8afc90313a38af90a046f8834  Kubo_0.2.0-alpha.1_amd64.deb
7ac8238ede580831b04859f66cf4e9cc37a4a1039abcc61b6a3d93373b8e796d  Kubo_0.2.0-alpha.1_aarch64.dmg
```

La aceptación se hizo con datos desechables y no certifica hardware físico ni
otras distribuciones. macOS sigue sin firma/notarización. MariaDB instalable,
pausa general, actualización/desinstalación, proyectos y descubrimiento de
herramientas de respaldo PostgreSQL privadas siguen pendientes. Es apta para
invitar a probar una alpha, no para anunciar paridad completa o versión estable.
Los archivos locales CLAUDE.md y .impeccable/ se conservaron fuera de los commits.
Las secciones siguientes conservan la evolución y los límites históricos.

# Prerelease Linux0.2.0-alpha.1 — 2026-12-04

Instalador implementado para una **prerelease de pruebas públicas**, sujeto a los
gates del workflow de publicación. La rama
`fixed/linux-prerelease` integra el trabajo anterior sin borrar archivos locales.
PR: https://github.com/Sramirei/Kubo/pull/1. Diseño y decisión en ADR0013;
guía de testers en TESTING.md y notas en releases/0.2.0-alpha.1.md.

## Alcance y construcción

Ubuntu22.04/24.04 x86_64, glibc2.35+, DEB; macOS Apple Silicon15+, DMG.
Linux incluye Apache2.4.71/PHP8.4.28, MySQL8.4.13 y PostgreSQL18.7, con bibliotecas
privadas, RPATH relativo, licencias y catálogo compilado SHA256. La preparación
no necesita servidores/compiladores/Docker instalados previamente. El DEB declara
sus dependencias de escritorio, que el gestor del SO instala normalmente.
macOS mantiene las descargas iniciales de MySQL/PG; el paquete web va incluido.
No se habilitan instaladores Intel, Windows, Linux ARM, RPM/AppImage.

## Fallos reales encontrados y corregidos

- [Run47381937148](https://github.com/Sramirei/Kubo/actions/runs/47381937148):
  PostgreSQL portable incluía libstdc++ que exigía GLIBC2.36. Se sustituyó por
  fuente oficial18.7 (SHA256441dfae4280cae3e0425e5f876f80559fb0731c140f1aae22b3e5a54d0411bfd),
  compilada en Ubuntu22.04; no se aumentó silenciosamente el mínimo a24.04.
- [Run47383952461](https://github.com/Sramirei/Kubo/actions/runs/47383952461):
  libpq rechazó OpenSSL estático por referencia a pthread_exit. Se conserva esa
  comprobación del upstream y se enlaza OpenSSL compartido de la base Ubuntu,
  copiado después como biblioteca privada del paquete.
- [Run47386441231](https://github.com/Sramirei/Kubo/actions/runs/47386441231):
  la auditoría detectó libpq del sistema al reescribir RPATH. Se conservan las
  rutas internas del paquete convertidas a ORIGIN relativas; se eliminan rutas
  externas al paquete. Regresión Node observada RED y luego GREEN.
- La prueba UI de restauración MySQL consultaba el mock antes de ejecutarse el
  efecto de refresco. Se espera ese efecto explícitamente;135 pruebas UI pasaron.
- La revisión independiente detectó posible reutilización de un draft/tag de otro
  commit. Se compara el commit inmutable del tag (incluidos tags anotados) y del
  borrador antes de subir archivos. Releases públicas no se sobrescriben.

- La CI detectó un error en el fixture Node del supervisor: ErrorLog /dev/stderr
  no puede abrir un descriptor socket creado por Node en Linux. Se usa un log en
  la carpeta temporal privada. La prueba local volvió a pasar HTTP real, EOF,
  parada del Apache propio y preservación de un listener ajeno. No se cambió
  el mecanismo de cierre ni se omitió la comprobación en Linux.

## Verificación local y gates remotos

- 135 pruebas UI pasaron (`npm test -- --maxWorkers=2`).
- 8 pruebas Node pasaron (`node --test scripts/tests/*.test.mjs`): dependencias
  glibc/privadas, ABI incompatible, RPATH/libpq, identidad de release y corrupción.
- Parser YAML, lint y diff-check pasaron. No se presentan como pruebas Linux nativas.
- Workflow Linux: construye, ejecuta99 pruebas Rust, prueba el controlador real con
  SQL/HTTP/cierre, ejecuta el asistente en WebKit nativo y genera el DEB. Luego
  instala ese DEB en runners nuevos22.04/24.04 y repite la primera apertura.
- Workflow de release: CI + matriz Linux anterior + aceptación del ejecutable
  optimizado macOS antes de crear draft. Adjunta solo DEB/DMG, SHA256SUMS y BUILD.json
  con versión, commit y run. Publicación para testers autorizada por el propietario.

El [candidato ac382cd](https://github.com/Sramirei/Kubo/actions/runs/47388334013)
ya pasó construcción/verificación, pruebas Rust, controlador nativo SQL/HTTP,
Clippy y primera apertura WebKit con instalación/parada de los tres servidores.
La publicación exige además el DEB instalado en runners nuevos22.04/24.04 y la
aceptación del ejecutable optimizado macOS. El BUILD.json adjunto al release
identifica la ejecución final que debe completar esos gates antes de crear draft.
No se declara pasada una máquina física por esos resultados.
GitHub Actions usa runners desechables reales; no equivale a todos los escritorios,
hardware físico o distribuciones Linux. No hay firma/notarización macOS. Las demás
limitaciones de datos/componentes, respaldos PostgreSQL, MariaDB, actualización y
proyectos se conservan en las notas; esto es una alpha de pruebas, no paridad estable.

# Instalación inicial B2 — revisión 2026-12-04

Rama `fixed/first-run-installer`; se preserva el checkout previo, sin reset/stash ni
commit que mezcle cambios. Alcance: [INSTALLATION](INSTALLATION.md),
[ADR0012](adr/0012-component-installer.md). Esta sección actualiza el estado B1
histórico conservado más abajo.

## Instalador: comportamiento implementado

- Primera apertura y Catálogo: selección de Apache/PHP y MySQL por defecto,
  PostgreSQL opcional, origen/tamaño/licencias/destino, contraseña, puertos altos,
  consentimiento, progreso, cancelación y resultado por componente. «Más tarde»
  persiste y permite volver desde Catálogo.
- Paquetes en `components`, datos/configuración en `services`, permisos privados,
  `flock`, staging identificable y publicación atómica tras tamaño/SHA256 y sondeo
  real de versión/arquitectura. Extracción rechaza escapes, enlaces externos,
  duplicados y exceso de expansión. Hardlinks internos se copian a inodos nuevos.
- Apache/PHP incluido y portable; MySQL/PG se descargan con HTTPS y hashes fijados
  en el catálogo del ejecutable. No necesita Homebrew/XAMPP/Docker/compilador en el
  destino. No instala nada global, no usa sudo ni modifica hosts.
- MySQL se inicializa sin red y recibe la contraseña por protocolo en socket
  privado. El bootstrap no registra consultas. Preparación verificada por SQL
  autenticado y datadir propio; no se conserva la contraseña del asistente.
- Inicio controla MySQL/PostgreSQL/Apache propios. La conexión al editor conserva
  motor/host/puerto/usuario y vuelve a pedir contraseña. Las bases de otros
  programas se conectan por separado, sin adoptar ni copiar datos.
- Cancelar/fallar conserva paquetes verificados e instancias completadas. Una
  preparación incompleta conserva archivos y puerto: el error pide revisar Inicio
  y elegir otro puerto. No reinicializa datos previos. Repetir preparación conserva
  IDs, puertos y credenciales de las instancias preparadas.

## Verificaciones de interfaz

| Comando | Resultado |
|---|---|
| `npm test -- --maxWorkers=2` | 135 pruebas pasaron, 21 archivos; se corrigió una espera del test de servicios para no pulsar antes de cargar proveedores |
| `npm run lint` | Pasó, sin advertencias; se excluye `.kubo-build` de fuentes vendorizadas |
| `npm run build` | TypeScript + Vite pasaron; también ejecutado al construir `.app` |
| `KUBO_CHROME_CHANNEL=chrome npm run test:e2e -- tests/acceptance/requirements.spec.ts tests/web.smoke.spec.ts` | 31 resultados esperados; 25 casos positivos y 6 brechas `test.fail` |
| `KUBO_CHROME_CHANNEL=chrome npm run test:e2e` | 209/210 resultados esperados, incluyendo 6 brechas conocidas; encontró un puerto deshabilitado del Catálogo sin explicación |
| `KUBO_CHROME_CHANNEL=chrome npm run test:e2e -- tests/acceptance/ui-audit.spec.ts -g 'Catálogo'` | Tras corregir la descripción, los 6 casos del Catálogo pasaron; no se repitió la suite completa de 16 minutos |

R04/R09 ya son casos positivos del asistente, con puente **simulado**. Las 6
brechas esperadas restantes son R02 general/pausa/MariaDB, proyectos, runtimes
ampliables, aplicar/revertir hosts `.test`, respaldos globales y configuración
ampliada. No equivalen a funciones completadas ni a prueba nativa del instalador.

## Verificaciones nativas

- `cargo test --manifest-path src-tauri/Cargo.toml --lib`: 98 pasaron, 38 integraciones
  opt-in ignoradas. Incluye integridad/extracción, symlinks internos, copias de
  hardlinks, bloqueo, staging ajeno conservado, consentimiento/preferencias,
  mínimo macOS y cierre del grupo FPM cuando termina su master.
- `node scripts/test-postgres.mjs --acceptance`: 8 casos PostgreSQL pasaron en su
  clúster desechable; no conecta al PostgreSQL personal ni al puerto5432.
- Adquisición real HTTPS de MySQL y PostgreSQL: se verificaron los archivos del
  catálogo y se publicaron en raíces temporales. Se encontraron y corrigieron
  problemas reales de symlinks encadenados, hardlinks de zonas horarias y versión
  de empaquetado MySQL. Las repeticiones usan caché de esos mismos bytes,
  comprobados otra vez con tamaño/SHA256; no se presentan como nuevas descargas.
- `installer::tests::native_installed_stack_roundtrip` pasó con los tres paquetes
  reales en una raíz nueva con espacios, usando el Controller. Autenticó MySQL y
  PostgreSQL, rechazó contraseñas incorrectas, verificó Apache/PHP, reinició y
  repitió sin duplicar instancias. La primera pasada adicional contra el `.app`
  también pasó y se reforzó después para detectar FPM superviviente.

Los fallos encontrados no se ocultaron: Apache carecía de módulos estáticos y
MySQL intentaba abrir `/dev/stderr.err`; se corrigieron y se repitió la prueba.
Una revisión independiente encontró el puerto reservado tras fallo y el mínimo
macOS ausente; se añadió recuperación explícita y gate15+. La ejecución completa
Rust detectó una carrera de duración de `flock` con descriptores duplicados:
regresión determinista RED, guard RAII con unlock al salir y suite GREEN.
PHP-FPM hacía setsid y escapaba del grupo Apache: se introdujo grupo privado
propio anclado por Child no recolectado antes de señales, regresión de cierre y
comprobación de PID al reiniciar/cerrar. Solo se terminaron4 procesos FPM de las
raíces temporales inequívocamente identificadas de estas pruebas anteriores.

## Cierre del paquete ejecutable

- `npm run tauri -- build --debug --bundles app --ci`: pasó. Se generó
  `src-tauri/target/debug/bundle/macos/Kubo.app`,137.31MiB. Info.plist verificado
  con LSMinimumSystemVersion15.0 y recurso web SHA256
  `f3c30d32be95b5e53b6c604706f7b84fcfa901e5682c0715917f35c31bbd6834`.
- La aceptación final utilizó **el binario y recursos de ese .app**, mediante
  `KUBO_TEST_SERVICE_BINARY`/`KUBO_TEST_INSTALLER_BUNDLE` exclusivos de tests:
  `KUBO_TEST_INSTALLER=1 KUBO_TEST_INSTALLER_CACHE="$PWD/.kubo-build/downloads" cargo test --manifest-path src-tauri/Cargo.toml installer::tests::native_installed_stack_roundtrip --lib -- --ignored --nocapture`.
  **1 pasó**,65.59s (último paquete, receta4): raíz recién creada, tres servicios, PHP ejecutado por HTTP
  (no código fuente), SQL autenticado y rechazo de contraseña incorrecta, fila
  MySQL conservada tras reiniciar, preparación cancelada conservada + reintento
  en puerto nuevo, repetición sin duplicar y cierre comprobado de los PID FPM
  al reiniciar y cerrar. No quedaron masters FPM de estas pruebas.
- `KUBO_TEST_OWNED_SERVICES=1 cargo test --manifest-path src-tauri/Cargo.toml services::tests::native_ --lib -- --ignored --test-threads=1`: **5 pasaron**;
  lifecycle/autenticación, listener ajeno intacto, fallo parcial, muerte forzada
  del padre desechable e inicialización interrumpida.
- `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings`:
  pasó. `cargo fmt --manifest-path src-tauri/Cargo.toml --check` y
  `git diff --check`: pasaron. Las últimas verificaciones Rust usaron
  `MACOSX_DEPLOYMENT_TARGET=15.0`, igual al bundle, para mantener ABI consistente.

- `npm run tauri -- build --debug --bundles app,dmg --ci`: pasó; generó también
  `src-tauri/target/debug/bundle/dmg/Kubo_0.1.0-alpha.1_aarch64.dmg`,56.86MiB.
  Es un instalable local de prueba, sin firma/notarización de distribución.
  `hdiutil verify` confirmó que su checksum es válido; tamaño59,625,418 bytes.
- Auditoría de comandos Mach-O sobre los tres tar verificados: se detectó que
  ApacheBench (`ab`, herramienta ajena a los flujos de Kubo) enlazaba OpenSSL de
  Homebrew. Se excluyó del paquete web, se incrementó la receta a4 y se regeneró
  catálogo/bundle. Los ejecutables necesarios de Apache/PHP no tenían ese enlace.
  La auditoría final examinó330 objetos Mach-O y no encontró dependencias de carga
  externas a rutas del sistema o rutas internas (`@...`). No confundir IDs de
  bibliotecas con comandos de carga. No sustituye la prueba de VM limpia.

## Límites de instalación y publicación

- Evidencia local: macOS26.4.1 Apple Silicon. La distribución exige macOS15+;
  no se prueba su mínimo exacto por haber pasado en26.4.1. Linux/Intel no tienen
  todavía catálogo de bases ni aceptación del instalador. CI tiene una prueba
  nativa arm64 configurada; no se declara ejecutada remotamente en esta sesión.
- **No se ha instalado en una VM/equipo completamente limpio.** Las instancias
  temporales usan exclusivamente binarios de componentes propios, sin heredar
  PATH para arrancarlos; ese aislamiento no sustituye la prueba de una máquina
  sin dependencias existentes. Esta sigue siendo una puerta de release.
- Descargas MySQL/PG requieren internet inicial. Apache/PHP viene dentro de Kubo.
  MariaDB instalable, actualización/migración, desinstalación y pausa general
  siguen pendientes. PHP incluye mysqlnd/PDOmysql/SQLite; extensiones adicionales
  y proyectos reales como WordPress no están aceptados por esta prueba.
- El resolver de herramientas de respaldo PostgreSQL desde componentes privados
  aún requiere integración/aceptación de máquina limpia. No se declara completo
  el editor por haber instalado un servidor.
- Build `.app` de desarrollo ad hoc; no firma de distribución/notarización ni
  prueba Gatekeeper en otro equipo. La validación nativa MCP contra el llavero del
  ejecutable conserva su limitación anterior. No se anuncia paridad completa con
  XAMPP/phpMyAdmin ni salida pública general.
- Menor diferido: marcadores `.installed` del constructor no codifican toda la
  receta; al cambiar recetas futuras se debe invalidar la caché afectada. Los
  paquetes del instalador siguen protegidos por sus hashes compilados.

# Servicios propios B1 — revisión 2026-12-03

Rama `fixed/managed-services`, conservando todos los cambios locales anteriores.
Esta entrega implementa PostgreSQL y Apache/PHP propios; no completa la instalación
del stack, MySQL/MariaDB gestionados ni la paridad de XAMPP. Instrucciones en
[SERVICES.md](SERVICES.md), decisión en [ADR 0011](adr/0011-managed-services.md).

## Implementación de servicios

- Registro versionado privado, marcador, IDs CSPRNG, escrituras atómicas y bloqueo
  `flock` exclusivo entre procesos. Un segundo Kubo no sobrescribe el registro ni
  adopta los procesos del primero. Sin autoarranque ni eliminación de datos.
- Proveedores detectados de PostgreSQL 14–18 con postgres/initdb/psql de igual major;
  rechazo de cambio mayor, inicialización incompleta y rutas/archivos con symlinks.
- Preparación PostgreSQL con contraseña elegida, enviada solo por pipe a initdb.
  TCP loopback SCRAM, socket corto privado en `/tmp` con peer; readiness mediante
  `SELECT current_setting('data_directory')` comparado con la instancia propia.
- Supervisor del mismo ejecutable, lease stdin y grupo privado; EOF por muerte del
  padre cierra únicamente sus hijos. SIGINT para parada rápida PostgreSQL, con
  rollback de transacciones abiertas; timeout antes de limpiar el grupo anclado.
- Apache/PHP reutiliza DomainManager aislado por instancia, docroot privado, dominio
  generado `.localhost`, prueba PHP real y logs. Los dominios previos se conservan.
- IPC enumerado, Inicio con preparación/acciones individuales y de grupo, confirmación,
  resultados parciales, logs 16 KiB y acceso al formulario PostgreSQL sin contraseña.
  Abrir sitio usa un comando nativo por ID con URL construida en Rust.

## Verificación de servicios

Host ejecutado: **macOS ARM64, PostgreSQL 18.6 y Apache/PHP de XAMPP existentes**.
Todas las pruebas nuevas usan directorios temporales, datos ficticios y puertos
aleatorios distintos de 5432. No se instalaron componentes ni se modificaron hosts,
configuraciones o bases externas.

- `npm test`: **130 correctas**, 20 archivos; incluye preparar, confirmar, errores
  por instancia, logs, apertura nativa y protección de edición pendiente.
- `cargo test --locked --manifest-path src-tauri/Cargo.toml`: **86 correctas, 36
  ignoradas**; doc-tests correctos. Los helpers y las pruebas nativas opt-in no se
  contabilizan como pasados por aparecer ignorados en esta orden.
- `KUBO_TEST_OWNED_SERVICES=1 cargo test --locked --manifest-path src-tauri/Cargo.toml services::tests::native --lib -- --ignored --test-threads=1`:
  **5 correctas**. PG: SCRAM correcto/incorrecto, persistencia al reiniciar/reabrir,
  rollback y desconexión con una transacción abierta, logs acotados sin contraseña;
  Apache: HTTP 200 y cuerpo PHP real, restart, puerto liberado y docroot conservado;
  grupo con fallo parcial y listener ajeno intacto; SIGKILL solo del padre desechable;
  initdb interrumpido después de observar trabajo real, sin marcador listo y sin
  posibilidad de arrancar ni ocultar el error mediante «Detener propios».
- `node scripts/test-postgres.mjs --acceptance`: **8 correctas**; CU-R07-05, 06,
  10, 11 y 15 mantienen su aceptación nativa, incluido reinicio del clúster desechable.
- `KUBO_CHROME_CHANNEL=chrome npx playwright test --fully-parallel --workers=4`:
  **210 casos conforme a expectativas: 202 correctos y 8 fallos esperados** que
  representan brechas todavía abiertas. Los dos nuevos casos verifican el flujo
  propio y layout a 720 px. Chrome usa IPC simulado: no acredita Tauri ni servidores.
- `npm run lint`, `cargo fmt --manifest-path src-tauri/Cargo.toml --check`,
  `cargo clippy --locked --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings`
  y `git diff --check`: correctos.

`npm run desktop:build -- --debug --ci` compiló el ejecutable macOS ARM64 en
`src-tauri/target/debug/kubo` (sin generar bundle ni publicación). Esta compilación
incluye los comandos/capabilities de servicios; no actualiza los instaladores alpha.

Prueba adicional del ejecutable real:

- Las mismas **5 pruebas nativas** se repitieron con
  `KUBO_TEST_SERVICE_BINARY=/Users/sebastianramirez/Desktop/projects/Kubo/src-tauri/target/debug/kubo`
  y `KUBO_TEST_OWNED_SERVICES=1`: **5 correctas**, usando el modo temprano de
  producción para inicialización/supervisión PostgreSQL. No son cinco casos nuevos;
  son la repetición del contrato con el binario construido, sin ventana ni llavero.
- `node scripts/test-domain-supervisor.mjs`: **correcto**, contra el ejecutable
  compilado; HTTP real, EOF de propiedad, cierre Apache y listener ajeno preservado.
  Los dos smokes son de proceso/backend, no aceptación visual nativa de Tauri.

## Fallos encontrados y corregidos en B1

El socket PG inicial usaba TMPDIR largo de macOS y excedía el límite Unix; ahora
usa `/tmp` canónico y privado. XAMPP macOS superó cinco segundos al validar su
configuración con mod_php: las sondas de este proveedor tienen ahora presupuesto
acotado de 12 s, coherente con el diagnóstico existente; las otras plataformas
conservan sus límites. La prueba Apache falló antes y pasó después del ajuste.

Una revisión independiente encontró tres P2: descarte de edición al abrir conexión,
escritura concurrente del registro y enlace «Abrir sitio» incompatible con el bloqueo
de nuevas ventanas de Tauri. Se corrigieron con pruebas que fallaron antes y pasaron
después. También se conserva el error de preparación incompleta tras detener el grupo.
La segunda inspección no encontró P1/P2 pendientes; no se presenta como ejecución de
pruebas. Un primer barrido Chrome tuvo timeout al recargar PostgreSQL/Administración;
se repitió el barrido completo con las fuentes estabilizadas y terminó conforme a
expectativas. Se conserva este antecedente; no se cambió la aserción para ocultarlo.

## Límites de esta entrega y dictamen público

**No listo todavía para anunciar «lo mismo que XAMPP y más».** Faltan MySQL/MariaDB
propios, catálogo/descarga/instalación limpia, pausa segura y la matriz real por SO.
Máximo 16 instancias, sin eliminación desde UI, sin migración mayor ni control de
servicios externos. Salud corresponde al arranque y vida del proceso, sin sondeo
continuo de consultas. Los logs se conservan únicamente durante esta sesión.

No se probó la ventana Tauri por interacción nativa ni Linux/Intel/Windows/Laragon;
CI configurada no equivale a ejecutada. PostgreSQL 14–17 son proveedores admitidos,
pero la evidencia local es de 18.6. Los instaladores públicos, firma/notarización y
pruebas de equipo limpio permanecen pendientes. Las limitaciones MCP del apartado
anterior, incluido el acceso al llavero desde el ejecutable, siguen vigentes y no
quedan resueltas por implementar servicios.

---

# MCP M1 implementado — revisión 2026-12-02

Diseño M1 aprobado explícitamente por el usuario. Rama nueva `fixed/mcp-m1`,
conservando el checkout y todos los cambios locales anteriores; sin stash/reset,
instalaciones de sistema, cambios de hosts, configuración de agentes personales,
turnos de IA ni publicación. Las otras cinco brechas de producto conservan sus
entregas en PUBLIC_READINESS.md; M1 no instala ni controla servicios generales.

## Qué se implementó

- Modo temprano `--mcp-stdio --client <id>` con SDK oficial rmcp 3.12.0;
  stdio externo y socket Unix privado/authenticado hacia la GUI abierta. Sin HTTP.
- Cliente/recursos explícitos por sesión, CSPRNG y Keychain/Secret Service con
  servicio separado. Tokens no exportados a IPC/config/argv/env/historial. Validación
  de propietario, permisos y symlinks del canal también antes de transmitir credenciales.
- Diagnóstico sin rutas/logs, esquema PostgreSQL ligado a OID, índices sin expresiones
  y FK solo entre recursos compartidos. No filas, defaults, funciones ni lectura de archivos.
- Propuestas SQL, expiración, revocación, actividad acotada y configuración JSON/TOML.
  Nunca ejecutan SQL. UI en Configuración → Agentes de IA; abrir una propuesta elige
  PostgreSQL y conserva el SQL anterior en un borrador separado, con destino humano.
- Límites por cliente/globales. Cancelar no libera el puesto del diagnóstico bloqueante
  ni browse_gate PostgreSQL antes de que el trabajo real termine/drene el driver.
- Comandos Tauri/capabilities enumerados; no dispatcher libre ni reconexión de perfiles.
  Fuentes/dependencias y uso en DEPENDENCIES.md, SECURITY.md y MCP.md.

## Regresiones y revisión independiente

Las pruebas iniciales detectaron el estado/tipos ausentes; las regresiones de creación
al desactivar/reactivar MCP, cambio de motor al abrir propuesta, descarte de destino
obsoleto y permisos del directorio fallaron antes del fix y pasaron después.
El test PostgreSQL retiene un lock real en pg_class **solo en el clúster desechable**,
observa la lectura esperando, cancela su await y prueba que browse_gate sigue ocupado
hasta liberar el lock. Reprodujo la liberación prematura y pasó tras conservar el
guard en la tarea que realmente drena el driver.

Un revisor independiente encontró P1 (worker diagnóstico tras cancelar) y P2 de
lifecycle PostgreSQL/canal y propuestas. Se corrigieron con regresiones. Su última
revisión confirmó los P1/P2 cerrados en código; la aprobación del revisor no se
presenta como ejecución de tests. Minor pendiente: al salir normalmente pueden
quedar entradas MCP obsoletas en el llavero; no reautorizan tras reiniciar, y se
borran al revocar/desactivar. Esta retención está documentada, no oculta.

## Resultados reales de esta revisión

Host: macOS ARM64, PostgreSQL 18.6 existente. No se usaron bases personales.

- `npm test`: **125 correctas**, 19 archivos. Selección/revocación, respuesta inválida
  y borrador separado sin ejecución incluidos.
- `cargo test --locked --manifest-path src-tauri/Cargo.toml`: **83 correctas, 29
  ignoradas**, doc-tests correctos. Las ignoradas no se contabilizan como pasadas.
- `node scripts/test-postgres.mjs --mcp`: **2 correctas** con PostgreSQL real,
  sin secretos en metadatos, sin escrituras por propuesta, aislamiento, OID obsoleto
  y compuerta retenida tras cancelar.
- `node scripts/test-postgres.mjs --acceptance`: **8 correctas**, CU-R07 pendientes
  de la tanda anterior siguen pasando, incluido reinicio del clúster propio.
- `KUBO_CHROME_CHANNEL=chrome npx playwright test --fully-parallel --workers=4`:
  **208 resultados esperados**, **200 éxitos y ocho fallos esperados de producto**,
  ningún fallo inesperado. El runner los resume como 208 passed; no se retiraron
  marcas `test.fail`. Duración 4,3 min. Es interfaz con IPC simulado.
- Tras ajustar la posición del borrador para preservar la barra de conexión, se
  repitió `tests/mcp.spec.ts`: correcto. Captura `test-results/mcp-proposal.png`
  inspeccionada; test conserva el SQL principal al venir de SQLite.
- Protocolos reales SDK + broker Unix en tests: 2025-11-25 con initialize y
  2026-07-28 con metadatos por petición; tools/list, autorización, llamadas y EOF.
  Almacén efímero inyectado solo en tests de núcleo, nunca fallback de producción.
- Lint, Clippy `--all-targets -- -D warnings` y `git diff --check`: correctos.
  Formato Rust aplicado y verificado tras completar los tests.
- `npm run desktop:build -- --debug --ci`: compilación web/desktop debug final
  correcta. No se generaron nuevos instaladores.
- `mcp_native_store_roundtrip` explícito con `KUBO_TEST_KEYCHAIN=1`: **correcto**
  con entrada temporal real creada/leída/eliminada en Keychain.
- Smoke al **ejecutable de producción** con cliente Node independiente:
  primera corrida y corrida de diagnóstico fallaron por timeout al leer la entrada
  temporal de Keychain, antes de conectar con el broker. La traza sin secretos se
  detuvo en `loading native credential`. El usuario confirmó un aviso macOS de acceso
  al llavero. El reintento con 120 s de espera también falló en esa fase: el paso
  manual no se completó durante la corrida. Se retiraron las entradas temporales y
  procesos propios al finalizar. **No se da por pasado este smoke de ejecutable.**
  Su cierre requiere repetirlo coordinando el permiso macOS; el roundtrip dentro
  del proceso de test sí está probado. No se modificaron ACLs ni protecciones del llavero.

## Archivos de esta entrega

Nuevos: `src-tauri/src/mcp/` (types/state/native/bridge/protocol/tests/postgres_tests),
`src-tauri/src/mcp_commands.rs`, `src-tauri/src/databases/agent.rs`,
`src/features/agents/`, permisos MCP generados, `scripts/test-mcp.mjs`,
`tests/mcp.spec.ts`, `docs/MCP.md` y plan M1.
Integración mínima: lib.rs/build.rs/Cargo/capabilities; agent_epochs/agent_status en
Dominios; App, DatabaseHub y DatabaseWorkspace; fixture de aceptación, script
PostgreSQL y CI. Documentación: README, SECURITY, DEPENDENCIES, ROADMAP,
PUBLIC_READINESS, diseño/ADR 0010, PRUEBAS_ACEPTACION y esta evidencia.

## Límites que siguen abiertos

- No recorrido autenticado desde una cuenta real Claude Code/Codex: no se consumieron
  turnos ni se alteraron sus configuraciones. SDK/protocolo no equivale a esa prueba.
- GUI nativa Tauri, Linux/Secret Service, Intel y AppImage instalada no se recorrieron
  aquí. Se añadieron pasos CI Linux para MCP/PostgreSQL y smoke stdio/almacén nativo;
  configurarlos no demuestra que hayan corrido. Windows sigue fuera de la matriz.
- M1 no aplica cambios por IA ni genera datos de prueba; esas capacidades son M2.
  Sin chat embebido, instalador de servidores ni gestión general de servicios.
- La seguridad tiene un alcance definido: no es una auditoría integral ni aislamiento
  frente a malware con los permisos del mismo usuario y acceso a su llavero.

# Diseño de MCP y entregas de producto — 2026-12-02

Se añadieron [diseño MCP M1](superpowers/specs/2026-12-02-kubo-mcp-design.md),
[ADR 0010 propuesto](adr/0010-local-agent-mcp.md) y
[entregas de salida pública](PUBLIC_READINESS.md); ROADMAP enlaza el alcance.
La elección de MCP está aprobada por el usuario; el diseño concreto espera revisión.
Una revisión independiente de planificación no encontró preguntas importantes
pendientes. Esto es revisión de diseño, no evidencia de implementación o seguridad
validada del futuro servidor.

En esta preparación solo se cambió documentación: no hay servidor MCP, herramientas
IA ni permisos nuevos ejecutables. Se revisaron rutas/módulos existentes y fuentes
primarias MCP/SDK/Claude Code/Codex. Verificaciones: enlaces locales de los documentos
y espacios del diff. No se repitieron pruebas de código: siguen siendo resultados
históricos de la tanda PostgreSQL de abajo, no una aceptación de MCP. No se instaló
software, configuraron agentes personales, conectaron bases ni tocaron hosts.

# PostgreSQL: aceptación nativa CU-R07-05/06/10/11/15 — 2026-12-02

## Estado de rama y alcance

Revisión local de `fixed/column-structure-editor`, HEAD `2178be1`. HEAD coincide
con la referencia local `origin/main` (0/0 commits); no se consultó el estado remoto
actual. La implementación ampliada estaba en numerosos cambios locales, incluidos
archivos sin seguimiento. Se conservaron: no hubo reset, checkout, stash, commit,
instalación del sistema, cambios de hosts, ni publicación. No se añadieron dependencias.

Cinco regresiones iniciales fallaron contra PostgreSQL real antes de corregir:
ordenar `json` y abrir una vista con columna `t` devolvían 42883; el editor ocultaba
el diagnóstico/posición; el script fallido mostraba una fila que PostgreSQL había
revertido; el reinicio devolvía 57P01 sin instrucción de reconexión.

## Cambios y evidencia por criterio

| Criterio | Corrección y aceptación real |
|---|---|
| CU-R07-05 | Filtro parametrizado escapa `%`, `_` y barra inversa como literales. Se conserva el orden nativo; solo si PostgreSQL rechaza la comparación con 42883 se prepara orden textual con colación C. Pruebas de `json`, `json[]` ascendente/descendente y dominio numérico (2 antes de 10). La regresión del dominio también falló antes del ajuste final. |
| CU-R07-06 | `row_to_json(t.*)` refiere a la fila completa: una vista con columna `t` se abre y sigue sin edición visual. |
| CU-R07-10 | Resultados múltiples; SQLSTATE, mensaje estructural permitido y posición original aportada por el servidor. Se ocultan fragmentos citados, contraseña configurada, mensajes arbitrarios de funciones y DETAIL/HINT/consultas internas. La cancelación espera a observar `PgSleep` en `pg_stat_activity`, cancela la operación correcta, comprueba 57014, ausencia de trabajo activo y reutilización de sesión; un identificador obsoleto no cancela. |
| CU-R07-11 | `affectedRows` es nullable: error o límite/interrupción producen conteo no confirmado, mostrado explícitamente en UI. Se verifican rollback implícito, transacción explícita abortada y COMMIT anterior que sí conserva una fila. No se inventa un conteo de cero escrituras ni se interpreta SQL para adivinar commits. |
| CU-R07-15 | Reinicio real por `pg_ctl` sobre el datadir recién creado por el runner; la sesión vieja pide comprobar el servidor y volver a conectar, y una conexión nueva consulta el catálogo. Se conserva la vía explícita Desconectar/conectar; no hay reintentos ni reejecución automática de SQL. |

Harness: `scripts/test-postgres.mjs --acceptance` selecciona explícitamente los
casos `postgres_acceptance*` y los serializa porque uno reinicia el servidor.
Crea datadir temporal `kubo-pg-test-*`, escucha solo en loopback, elige puerto
aleatorio distinto de 5432 y detiene/elimina exclusivamente ese clúster al salir.
Las pruebas exigen `KUBO_TEST_PG_ISOLATED=1`; no leen perfiles del usuario. El
password de fixture es sintético y el clúster usa trust; esta tanda no certifica
autenticación por contraseña ni Keychain. Se añadió el comando a CI Linux;
configurarlo no equivale a haberlo ejecutado en Linux.

## Archivos modificados en esta tarea

- Núcleo: `src-tauri/src/databases/{mod,postgres,query,types}.rs` y el nuevo
  `src-tauri/src/databases/acceptance_tests.rs`.
- UI: `src/features/databases/{types.ts,SqlEditor.tsx}` y el nuevo
  `src/features/databases/SqlEditor.test.tsx`.
- Harness/CI: `scripts/test-postgres.mjs`, `.github/workflows/ci.yml`.
- Documentación: `docs/PRUEBAS_ACEPTACION.md`, `docs/DATABASES.md`, `docs/VALIDATION.md`.

El resto de archivos existentes conserva sus hashes de inicio de esta tarea;
no se eliminaron archivos previos. Las ediciones sobre archivos ya modificados
se limitaron a los bloques descritos arriba.

## Verificaciones de esta tanda

Host real: macOS ARM64, PostgreSQL 18.6 existente, sin instalaciones adicionales.

- `node scripts/test-postgres.mjs --acceptance`: **8 correctas** con motor real.
- `node scripts/test-postgres.mjs`: **2 correctas**, incluidas workspace y explorer.
- `node scripts/test-postgres.mjs --structure`: **2 correctas**, estructura y restricciones.
- `npm test`: **122 correctas**, 17 archivos; dos nuevas verifican conteos SQL en UI.
- `npm run lint`: correcto.
- `node scripts/test-postgres.mjs --backups`: **1 correcta**, respaldo/restauración real.
- `cargo test --locked --manifest-path src-tauri/Cargo.toml`: **70 correctas, 25
  ignoradas por defecto**, doc-tests correctos. Las integraciones explícitas anteriores
  se ejecutaron por separado, no se presentan las ignoradas como pruebas pasadas.
- `npm run desktop:build -- --debug --ci`: compilación web y desktop debug final correctas.
- Formato Rust `cargo fmt --manifest-path src-tauri/Cargo.toml --check` y
  `git diff --check`: correctos.
- `cargo clippy --locked --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings`:
  correcto, sin advertencias.
- `KUBO_CHROME_CHANNEL=chrome npx playwright test --workers=4`: **207 casos con
  resultado esperado**, salida 0, `failedTests: []`. El runner los resume como
  “207 passed”: se distinguen **199 éxitos y 8 fallos esperados** (`test.fail`) de
  funciones de producto pendientes; **0 fallos inesperados**. Incluye 189 casos
  de aceptación/auditoría y 18 recorridos adicionales. El fixture IPC sigue siendo
  simulado; no es evidencia nativa de los cuatro motores. Duración: 14,1 minutos;
  no se retiró ninguna marca de brecha para obtener una suite verde.
- `npm audit --omit=dev --json`: 0 vulnerabilidades npm reportadas en dependencias
  de producción. No audita crates Rust, dependencias del sistema ni toda la seguridad.

Límites: la integración real usa el adaptador Rust; Playwright utiliza IPC simulado.
No se recorrió la ventana Tauri nativa, no se probaron Linux/Intel/Secret Service,
ni se generaron o instalaron paquetes de distribución. No certifica versiones
anteriores de PostgreSQL, tipos de extensiones ni todos los demás criterios R07.
Las vistas siguen teniendo paginación sin instantánea transaccional; otros clientes
pueden cambiar datos entre páginas. El fallback textual no representa orden numérico
para JSON ni orden semántico específico de tipos sin comparación nativa.

# Preparación para salida pública — revisión local 2026-12-02

**Dictamen: esta rama no está lista como versión estable del sistema completo.**
Puede prepararse como candidata a una nueva alpha de alcance explícito una vez
cerradas las verificaciones de distribución. Completar estos cinco criterios
PostgreSQL no cierra R01–R10 ni convierte la auditoría visual simulada en QA nativa.

## Decisión con los cinco criterios solicitados

| Pregunta | Dictamen actual | Evidencia y límite |
|---|---|---|
| 1. ¿Instalar Kubo permite iniciar, pausar y detener servicios como gestor general? | **No** | `src/App.tsx` mantiene Iniciar todo/Detener todo deshabilitados; el diagnóstico no controla servicios externos. Dominios sí inicia/detiene su Apache propio aislado, pero eso no administra todo el stack ni implementa pausa. |
| 2. ¿Instala Apache, MySQL/MariaDB y PostgreSQL? | **No** | Catálogo y asistente inicial están pendientes (R04/R09). Necesita servidores y herramientas existentes; conectarse no los instala ni arranca. La distribución oficial de [XAMPP](https://www.apachefriends.org/index.html) enumera Apache, MariaDB, PHP y Perl. |
| 3. ¿Reutiliza instalaciones y abre bases existentes? | **Parcial** | Hay detección de instalaciones y proveedor Apache/mod_php XAMPP en macOS/Linux; los adaptadores conectan por TCP loopback a servidores activos compatibles con host/puerto/usuario/contraseña y permisos válidos. No necesita importar/copiar la base. No descubre contraseñas ni garantiza reconocimiento automático de todo proveedor. Laragon/Windows no está validado ni forma parte de la matriz actual. Aquí no se abrieron bases personales: solo instancias desechables. |
| 4. ¿El editor es como phpMyAdmin? | **Parcial** | Comparte organización de explorador, datos, SQL, estructura e importación/exportación, con UI propia y capacidades distintas por motor. No es un clon ni tiene paridad total; la matriz PostgreSQL no prueba MySQL/MariaDB. [phpMyAdmin](https://www.phpmyadmin.net/) administra MySQL/MariaDB y documenta capacidades adicionales. Véase PHPMYADMIN_PARITY.md y las guías de cada adaptador. |
| 5. ¿Se puede afirmar “hacemos lo mismo de XAMPP, pero más extendido”? | **No** | Tener más adaptadores de bases de datos no compensa la ausencia de instalación y control general de servicios. La afirmación atribuiría funciones aún pendientes. |

Por estos criterios, **no aprobar la salida como sustituto ampliado de XAMPP**.
Un alcance comunicable para una futura alpha, después de las verificaciones de
empaquetado, sería: “Kubo es un administrador local de bases de datos y dominios
PHP/HTML que aprovecha instalaciones existentes; la instalación de servidores y
su control general todavía están en desarrollo”. Esta descripción debe acompañar
los límites por motor y plataforma, sin sugerir que la versión anterior publicada
ya incluye todos los cambios del checkout.

## Condiciones pendientes de publicación

Pendientes que impiden afirmar una salida completa:

1. Funciones de producto: R02 (servicios), R03 (proyectos), R04 (catálogo), catálogo
   ampliable R05, resolución `.test` aplicada/revertida R06, respaldos globales R08,
   asistente de equipo limpio R09 y configuración R10 siguen declarados como brechas
   en aceptación. Mantener esos fallos esperados y el alcance público honesto.
2. Ejecutar CI del commit final en macOS ARM64/Intel y Linux, incluidas aceptación
   PostgreSQL, Secret Service y smoke WebView. Esta revisión local no verifica CI remoto.
3. Preparar una versión nueva (los manifiestos siguen en `0.1.0-alpha.1`), changelog
   y notas que reflejen administradores/dominios actuales; integrar y revisar también
   los archivos nuevos sin seguimiento. No reutilizar la versión pública anterior.
4. Generar instaladores y probar hashes, instalación/desinstalación/actualización en
   equipos limpios por plataforma. Un build debug no prueba DMG, DEB, RPM ni AppImage.
   Firma/notarización permanecen pendientes según RELEASING.md; cualquier alpha sin
   firma debe explicarlo, y la salida estable requiere resolver su política.
5. Actualizar SECURITY.md antes de publicar esta ampliación: aún describe un único
   IPC de lectura y ausencia de credenciales/listeners, mientras el código actual
   escribe bases/archivos, usa Keychain/Secret Service y gestiona Apache propio.
   La descripción del bundle también sigue describiendo solo diagnóstico inicial.
6. Completar QA nativa y accesibilidad (foco de diálogos, lector de pantalla, contraste),
   matriz de motores/versiones y revisión de avisos/licencias transitivas. Las pruebas
   de navegador con fixture no sustituyen estos resultados.

No se publicó, firmó ni modificó ningún release durante esta revisión. La evaluación
se basa en el checkout y sus documentos, no en una auditoría integral de seguridad
ni en una inspección del estado público actual de GitHub.

# Aceptación e interfaz: revisión del reporte — 2026-12-01

Correcciones en `src/App.tsx` (tooltips, búsqueda sin navegación involuntaria y
retirada del texto muerto de bases de datos) y `mongo/MongoWorkspace.tsx`
(validación de listas de perfiles, error visible y preservación de estado).
Tres regresiones nuevas cubren respuestas `null` al cargar, guardar y eliminar
perfiles. Se completan ayudas en StructureEditor, QueryLibrary, RecordEditor,
TableOperations, BackupPanel y AdministrationPanel: diez controles en seis vistas.
No se añaden dependencias ni se implementan funciones de producto ficticias.

Pruebas reales ejecutadas en macOS:

- Antes de corregir: aceptación por requisito con 3 fallos reales y 24 resultados
  esperados; chequeo aislado de deshabilitados con 6 fallos y 21 éxitos. Las tres
  regresiones nuevas MongoDB también fallaron antes del guard.
- `npm test`: 120 pruebas correctas en 16 archivos, incluidas las 9 de MongoDB.
- `npm run lint`, `npm run build`, `npm run desktop:build -- --debug --ci` y
  `git diff --check`: correctos. Ejecutable debug recompilado, sin publicar.
- Aceptación completa: 189 casos, 181 éxitos y 8 fallos esperados, sin fallos
  inesperados. Al revisar logs se detectó que la prueba de botones no vigilaba
  errores durante acciones y el fixture SQLite omitía `sqlite_save_profile`.
  Se completó el contrato de ese fixture y se añadieron listeners/asserts de
  pageerror y console.error al recorrido de botones.
- Verificación final tras ese ajuste: 27 recorridos de botones correctos y,
  después, las otras 162 comprobaciones correctas según su estado esperado.
  Los informes JSON contienen 189 IDs únicos sin solapamiento: 181 éxitos,
  8 fallos esperados de producto, 0 fallos inesperados y 0 flaky.
  Comandos: `KUBO_CHROME_CHANNEL=chrome npx playwright test tests/acceptance/
  --fully-parallel --workers=4`; la verificación final se dividió con
  `--grep 'ningún botón habilitado'` y `--grep-invert 'ningún botón habilitado'`.
- Ayuda de columna generada inspeccionada por teclado en Chrome a 720 y 1280 px;
  detector mecánico de Impeccable sobre los ocho componentes editados: sin hallazgos.
- `node scripts/test-postgres.mjs`: 2 integraciones reales correctas, incluida
  `postgres_workspace_roundtrip_explorer`. El bloqueo descrito en el reporte ya
  estaba corregido en esta rama con finalización interna bajo compuertas propias.
- `node scripts/test-mysql.mjs`: integración correcta MariaDB 10.4.28 usando un
  datadir y base nuevos del script. No prueba Oracle MySQL.
- `cargo test --locked --manifest-path src-tauri/Cargo.toml sqlite::`: 14 pruebas
  correctas con archivos temporales reales; no equivale a recorrer todos los
  diálogos nativos del motor.

MongoDB real 8.0.38 ya tiene evidencia previa en esta conversación y las secciones
siguientes; no se repitió en esta tanda. La auditoría visual usa IPC simulado y
no certifica los adaptadores nativos. Los ocho fallos esperados siguen declarando
brechas de producto, no requisitos completos. No se ejecutaron Linux/Secret Service,
ni se instaló software, se modificaron hosts o se accedió a bases personales.
Documentación de casos y comandos: [PRUEBAS_ACEPTACION.md](PRUEBAS_ACEPTACION.md).

# Auditoría E4: supervisor de Apache — 2026-12-01

Implementación en `domains/supervisor.rs`, integración de arranque/cierre en
`domains/mod.rs` y entrada interna previa a Tauri en `lib.rs`. Usa el mismo
binario, proveedor cerrado y tubería privada; sin shell, dependencia adicional,
PID recuperado ni control de servicios ajenos. [ADR 0009](adr/0009-domain-process-supervisor.md).

Verificación macOS ARM64 con Apache 2.4.56/PHP 8.2.4 de XAMPP existente:

- `cargo test --locked --manifest-path src-tauri/Cargo.toml`: 70 correctas,
  17 ignoradas por defecto; doc-tests correctos.
- `cargo test --locked --manifest-path src-tauri/Cargo.toml domains:: -- --include-ignored`:
  17 entradas correctas: nueve pruebas de núcleo, seis integraciones Apache
  reales y dos entradas auxiliares de procesos que no actúan fuera del harness.
  El padre de prueba se mata con SIGKILL, sin callbacks de cierre, mientras un
  trabajador PHP ejecuta una petición lenta. Apache libera su puerto y el
  trabajador no responde; un listener ajeno y el proyecto quedan intactos.
  También comprueba el cierre explícito del pipe y los casos anteriores de
  lifecycle, rutas, archivos sensibles, `.htaccess`, HTML y MIME.
- `npm run desktop:build -- --debug --ci`: compilación macOS debug correcta,
  incluido TypeScript/Vite; sin bundle ni publicación.
- `node scripts/test-domain-supervisor.mjs`: HTTP real desde el modo interno del
  ejecutable compilado; EOF detiene Apache y preserva el listener ajeno. Esta
  prueba complementa el harness Rust, sin afirmar un recorrido visual Tauri.
- Clippy `--all-targets -- -D warnings`, formato Rust y ESLint del nuevo script:
  correctos. `git diff --check` correcto.

Se amplió `.github/workflows/ci.yml` para las regresiones de dominios y el smoke
compilado en Linux; esa corrida no se ejecutó desde este entorno. Tampoco se
prueban aquí AppImage/DEB, la terminación independiente del propio supervisor ni
la recuperación de Apache huérfanos creados por versiones anteriores. La app no
adopta esos procesos. La parada del supervisor termina deliberadamente su propio
grupo con SIGKILL tras solicitar TERM al Apache; ese estado es parte del protocolo.
El resto de errores PostgreSQL y de producto de la auditoría continúa pendiente.

# Auditoría: primera tanda de correcciones — 2026-12-01

Alcance: C1 (ruta del test de llavero), E5/E6 (acceso a respaldos y `.htaccess`),
E12/E13 (MIME y HTML). Cambios de núcleo en `domains/mod.rs`, regresiones en
`domains/tests.rs` y ajuste del test `postgres_secure_reconnect` en
`databases/tests.rs`. Sin dependencias nuevas ni configuración de sistema.
Plan y pendientes: [correcciones de auditoría](superpowers/plans/2026-12-01-audit-corrections.md).

Evidencia de reproducción previa a los cambios:

- El nuevo test de HTML falló por exigir `index.php`.
- El nuevo smoke HTTP real leyó `backup.sql` con respuesta 200 y contenido
  de fixture. Tras añadir reglas devuelve 403, sin el contenido privado.
- La prueba de directivas `.htaccess` detectó un 500 con el log exacto
  `Option MultiViews not allowed here`; se autorizó la opción explícitamente.

Verificación local macOS:

- `cargo test --locked --manifest-path src-tauri/Cargo.toml`: 70 correctas,
  13 ignoradas por defecto y doc-tests correctos. Una corrida concurrente con
  la compilación Tauri falló en rustdoc por dependencias no encontradas; al
  repetir todos los comandos secuencialmente, pasó sin cambios adicionales.
- `cargo test --locked --manifest-path src-tauri/Cargo.toml domains:: -- --include-ignored`:
  13 correctas, incluidas cuatro integraciones Apache/PHP reales. Regresiones
  de backup SQL comprimido y claves con 403, incluso tras `.htaccess`, entrada
  HTML y Content-Type GIF/MJS/TTF, directivas habituales y subcarpeta denegada.
  Usó Apache 2.4.56/PHP 8.2.4 de XAMPP existente con carpetas y puertos propios.
- `cargo clippy --locked --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings`,
  `cargo fmt --manifest-path src-tauri/Cargo.toml --check` y `git diff --check`:
  correctos. No se modificó frontend; el build nativo volvió a validar TypeScript.
- `node scripts/test-postgres.mjs --secure-store`: reconexión segura correcta
  en PostgreSQL 18.6 desechable y Keychain. Guardar, cargar y eliminar ahora se
  ejecutan en `spawn_blocking`, como los wrappers IPC existentes. La corrección
  de C1 requiere repetición con Linux Secret Service; no se confirma CI remoto.
- `npm run desktop:build -- --debug --ci`: aplicación macOS debug compilada,
  incluido `npm run build` (TypeScript/Vite). No se publicó instalador.

La terminación forzada y supervivencia de Apache (E4) sigue pendiente; no se
adoptan PIDs persistidos ni se señalan procesos ajenos para ocultar el problema.
Los archivos sensibles de nombre arbitrario y proyectos PHP no confiables no
quedan protegidos por una lista de extensiones. HTML sigue requiriendo el
proveedor Apache/mod_php existente y su sonda independiente.

# Administrador local de cuatro motores — 2026-12-01

Integración de estructura y restricciones PostgreSQL, respaldos, SQLite,
MySQL/MariaDB y MongoDB, administración PostgreSQL, favoritos e historial
opcional de metadatos. El selector conserva sesiones y borradores por motor.
El cierre de ventana coordina los motores y espera cancelación/limpieza.
Alcance: [plan de entrega](superpowers/plans/2026-11-30-database-completion.md)
y [matriz de capacidades](PHPMYADMIN_PARITY.md).

Resultados actuales en macOS ARM64:

- `npm test`: 117 pruebas correctas en 16 archivos; clientes inyectados para UI.
- `npm run lint` y `npm run build`: correctos.
- `cargo test --locked --manifest-path src-tauri/Cargo.toml`: 69 correctas,
  11 ignoradas por defecto; las integraciones seleccionadas abajo se ejecutaron
  explícitamente. Incluye 14 pruebas SQLite con archivos temporales reales.
- `cargo clippy --locked --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings`
  y `cargo fmt --manifest-path src-tauri/Cargo.toml --check`: correctos.
- `git diff --check`: correcto.
- `KUBO_CHROME_CHANNEL=chrome npm run test:e2e`: 18 pruebas correctas;
  navegación, confirmaciones, estructura, respaldos, administración y cambio de
  motor conservando borradores. Capturas de los cuatro motores a 720 y 1280 px
  en `test-results/engine-*.png`; MongoDB 720 px inspeccionada. Estas pruebas
  usan el bridge de fixtures del renderer, no sesiones reales de la ventana Tauri.
- `node scripts/test-postgres.mjs --structure`: dos integraciones reales correctas
  en PostgreSQL 18.6 privado: restricciones compuestas, dependencias, permisos,
  rollback, herencia y carrera de sustitución de tabla tras esperar bloqueo.
  Incluye cierre con una consulta SQL activa.
- `node scripts/test-postgres.mjs`: dos integraciones reales correctas de datos,
  SQL, CSV, navegación, renombrado y borrado de bases. La primera corrida detectó
  una espera sobre los propios bloqueos al cerrar sesiones para renombrar;
  se separó la retirada interna de la sesión y se repitió el flujo completo verde.
- `node scripts/test-postgres.mjs --backups`: una integración real correcta;
  round-trip de datos, IDENTITY, índices, FK y ACL, nombres especiales, destinos
  existentes, archivos inválidos, limpieza, cancelación y carreras de publicación.
- `node scripts/test-mysql.mjs`: integración real correcta en MariaDB 10.4.28
  usando binarios XAMPP existentes y un datadir/puerto privados. Incluye CRUD,
  SQL, precisión de tipos, CSV, respaldo v2 con objetos programables,
  restauración, conflictos y cancelación de transferencias.
- `KUBO_MONGO_BIN=<mongod verificado> node scripts/test-mongo.mjs`: integración
  real correcta en MongoDB Community 8.0.38 autenticado y desechable. Incluye
  tipos BSON, concurrencia, validadores, índices, JSONL, respaldo/restauración,
  cancelación y preservación de destinos creados por otra sesión. El binario
  portable de QA se obtuvo de fastdl.mongodb.org, cotejando el manifiesto oficial
  SHA256 `5c372533187a7789b6b2f4d7856f0651557dfbed572dbe5f4c23f43578fc74df`
  antes de ejecutar. No se instaló un servicio del sistema.
- `npm run desktop:build -- --debug --ci`: compilación nativa macOS correcta,
  ejecutable en `src-tauri/target/debug/kubo`; sin bundle ni publicación.
- Revisión de integración: 82 comandos de los clientes contrastados con handlers,
  manifiesto y permisos de la ventana principal, sin faltantes.

La revisión independiente inicial de restricciones identificó cinco problemas
(bloqueo/identidad, herencia, nombres ambiguos, lecturas repetidas y estado de
formulario); se corrigieron con regresiones. La revisión independiente final
completa no pudo ejecutarse por límite de uso de los subagentes. Se realizó
revisión y validación integrada por el coordinador; no equivale a esa auditoría.

Límites: sin pruebas en Linux, Oracle MySQL ni interacción manual completa de
selectores/WebView Tauri. Los perfiles de los motores nuevos no tienen prueba
integrada del almacén seguro del sistema. MongoDB standalone requiere pausar
escrituras externas para consistencia global; la publicación de una base puede
ser parcial. MySQL confirma DDL implícitamente y una restauración fallida puede
dejar parte de su base nueva; los archivos son de confianza, sin promesa de
sandbox SQL. No hay paridad visual universal entre motores, conexiones remotas
ni formatos de oficina nuevos. No se accedió a bases personales ni se publicó
un instalador. Las validaciones históricas siguientes corresponden a incrementos
anteriores y conservan sus propios conteos y límites.

# Tipos y valores predeterminados de columnas — 2026-11-30

Continuación del editor de estructura. Formulario React por columna, selección
explícita del tipo, límites de modificadores y default cerrado literal/NULL/fecha,
quitar default, confirmación exacta y transacción existente. Se revalida bajo
bloqueo que la columna exista y no sea IDENTITY/generada. Sin dependencias nuevas.
Plan: [tipos y defaults](superpowers/plans/2026-11-30-column-type-defaults.md).

Verificación local en macOS:
- RED inicial: siete regresiones frontend por ausencia del formulario y contrato
  Rust rechazando `setColumnType`. GREEN después de implementar las acciones.
- `npm test`: 80 pruebas correctas en ocho archivos. Incluye cancelar, errores sin
  éxito optimista, vacío/NULL/fecha/quitar default, validación UTF-8, permisos UI,
  protección de columnas generadas e invalidación del formulario al cambiar tabla.
- `npm run lint`, `npm run build` y `git diff --check`: correctos.
- `npm run desktop:build -- --debug --ci`: ejecutable macOS debug compilado
  en `src-tauri/target/debug/kubo`; sin bundle ni publicación.
- `cargo test --locked --manifest-path src-tauri/Cargo.toml`: 39 correctas y siete
  integraciones/nativas ignoradas por defecto.
- `node scripts/test-postgres.mjs --structure`: una integración real correcta en
  PostgreSQL desechable, loopback y puerto distinto de 5432. Comprueba widening,
  rechazo de narrowing/conversión sin cast de asignación, vista dependiente,
  rollback y preservación de filas/catálogo; defaults literales con comillas,
  barras y Unicode con standard_conforming_strings on/off, vacío frente a texto
  NULL y NULL real, DROP DEFAULT, fecha/hora actual y rechazo de tipo incompatible.
  Comprueba además permisos reales y guardas Rust de IDENTITY/generadas para las
  tres acciones. No se accedió a bases personales.
- `cargo clippy --locked --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings`
  y `cargo fmt --manifest-path src-tauri/Cargo.toml --check`: correctos.
- `KUBO_CHROME_CHANNEL=chrome npm run test:e2e`: 14 smoke correctos. Flujo nuevo de
  tipo/default con confirmación, cancelar, nombre exacto y refresco, a 720 px sin
  desbordamiento de página. Captura inspeccionada en
  `test-results/column-type-defaults-720.png` (renderer con fixture, sin BD real).

Durante QA se corrigieron dos selectores de pruebas: una consulta global de texto
hallaba la expresión tanto en tabla como formulario; se acotó al formulario. El
selector Playwright de etiqueta exacta del select se cambió al rol combobox con
su nombre accesible, confirmado en el snapshot. Ambas suites se repitieron verdes.

Límites: no se probó esta revisión en Linux ni el flujo completo en ventana Tauri;
no se publicaron instaladores. Cambios de tipo pueden bloquear/reescribir tablas
y redondear datos según PostgreSQL; la UI lo advierte. Sin expresiones USING,
CASCADE ni retirada automática de defaults/restricciones. Los defaults de catálogo
no se ejecutan como entrada del formulario. IDENTITY/generadas y expresiones
avanzadas se administran desde SQL. Tipo y default son cambios independientes.
Referencia semántica: [ALTER TABLE PostgreSQL 18](https://www.postgresql.org/docs/18/sql-altertable.html).

# Nulabilidad de columnas existentes — 2026-11-30

Se añade `setNullable` al contrato de estructura existente y botones Exigir valor /
Permitir NULL con confirmación exacta por columna. No hay dependencias nuevas,
instalaciones ni cambios de arquitectura. Archivos de implementación:
`src/features/databases/StructureEditor.tsx` y `src-tauri/src/databases/structure.rs`.
Plan: [edición de nulabilidad](superpowers/plans/2026-11-30-column-nullability.md).

Resultados locales en macOS:
- RED inicial: tres pruebas UI fallaron por falta del control y la prueba Rust
  falló por acción `setNullable` desconocida. GREEN tras la implementación.
- `npm test`: 71 pruebas correctas en ocho archivos.
- `npm run lint` y `npm run build`: correctos.
- `cargo test --locked --manifest-path src-tauri/Cargo.toml`: 38 correctas,
  siete integraciones/nativas ignoradas por defecto.
- `node scripts/test-postgres.mjs --structure`: una integración real correcta,
  en clúster temporal y puerto distinto de 5432; SET/DROP NOT NULL, rechazo de
  NULL existentes y preservación de datos/catálogo, rechazo PK/IDENTITY, nombres
  con comillas, rollback y rol sin permisos. No se tocaron bases personales.
- `cargo clippy --locked --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings`,
  `cargo fmt --manifest-path src-tauri/Cargo.toml --check` y `git diff --check`: correctos.
- `KUBO_CHROME_CHANNEL=chrome npm run test:e2e`: 13 smoke correctos. El nuevo flujo
  verifica cancelar, exigir nombre exacto y refrescar ambos sentidos. Es renderer
  con fixture explícita; PostgreSQL se comprueba en la integración anterior.

No se ejecutó smoke de esta revisión en Linux ni interacción completa en la app
nativa. No se generaron ni publicaron instaladores. Cambiar tipos/defaults,
relaciones visuales y backups/restauración permanecen pendientes. PostgreSQL puede
bloquear o recorrer tablas y propagar DDL a tablas heredadas; se advierte antes de
confirmar. No se rellenan ni eliminan NULL automáticamente.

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

## Dominios locales y auditoría — 2026-12-05
Entorno: Ubuntu 24.04 x86_64 en la nube, rama `fixed/local-domains`.
- `npm test`: 137 pruebas correctas en una corrida completa; en otra posterior, con
  Playwright en paralelo, falló una de `DatabaseWorkspace.test.tsx`, que pasó (37/37) sola.
- `npm run lint`, `npm run build`, `npm audit` (0 avisos): correctos.
- Playwright con Chrome: 210 correctas, incluidas las brechas marcadas `test.fail`.
- Rust 1.97 con `--ignore-rust-version`: 107 correctas, 38 ignoradas; dominios con
  Apache/mod_php del sistema, incluidas ignoradas: 23 correctas. Clippy sin avisos.
- `CGIPassAuth`: reproducción manual con Apache y PHP-FPM 8.3.
- Sin probar: macOS, ventana nativa, diálogos `osascript`/`pkexec`, escritura real de
  `/etc/hosts`, paquete FPM de Kubo y Rust 1.100.1.

## Dominios detectados y edición — 2026-12-06
Entorno: contenedor Linux aarch64 sin toolchain de Rust, rama `feat/detect-local-domains`.
- Interfaz: `tsc --noEmit` y `eslint --max-warnings 0` sin avisos; `vitest run`: 145
  pruebas correctas en 23 archivos, incluidas las nuevas de importar, ver origen y editar.
- **Rust sin compilar ni ejecutar**: `detect.rs`, `DomainManager::update`, los comandos
  `domain_detect`/`domain_update` y sus pruebas se escribieron sin `cargo`, `rustfmt` ni
  `clippy`. Los comprueba la CI (`cargo fmt --check`, `clippy -D warnings`, `cargo test`);
  antes de integrar hay que ver `Kubo checks` en verde o ejecutar `cargo fmt` y
  `npm run test:native` en un equipo con Rust 1.100.
- Sin probar: lectura de ubicaciones reales de MAMP, Herd y Laragon; detección en Windows;
  ventana nativa en macOS y Linux.

## Dominios estáticos y proxy — núcleo (tarea 3, 7 de diciembre de 2026)

Verificado en Linux (entorno en la nube, Rust 1.97 con `--ignore-rust-version`; CI usa 1.100.1), con Apache 2.4.58 y PHP 8.3 del sistema y usuario sin privilegios:

- `cargo fmt --check` y `cargo clippy --all-targets -- -D warnings`: sin avisos.
- `cargo test --lib`: 138 correctas, 0 fallidas, 47 ignoradas.
- Pruebas reales ignoradas ejecutadas aparte: 12 de 12 (7 regresiones de dominios PHP, 1 estático, 1 proxy con Vite y 3 de entorno de proyecto). El proxy cubre HTTP, rechazo de `Host` ajeno (421), SSE, WebSocket de HMR y recarga.
- `npm run lint`, Vitest (152 de 152) y `node scripts/check-pr-tests.mjs`: correctos.

Limitaciones:

- El Apache propio de Kubo (`build-stack.mjs`, `build-linux-stack.mjs`) se compila sin `mod_proxy_http`: el proxy falla con un mensaje claro con ese proveedor hasta publicar un componente nuevo.
- La interfaz de dominios aún no envía `target` ni reconoce el estado `ready` (tarea 4).
- Puede pasar hasta 1 s entre la caída del proyecto y la detención del proxy.
- Sin probar: macOS, y el dominio estático con el Apache propio de Kubo.

## Dominios estáticos y proxy — interfaz (tarea 4, 7 de diciembre de 2026)

Verificado en Linux (entorno en la nube):

- Vitest: 160 de 160; ESLint, `npm run build` y `node scripts/check-pr-tests.mjs`: correctos.
- Playwright con Chrome sobre un IPC simulado: 25 de 25 (sin `tests/acceptance`). Formularios estático y proxy sin desbordamiento a 380, 720 y 1280 px.
- La ejecución completa que incluía `tests/acceptance` se interrumpió tras más de 10 minutos sin terminar; no hay resultado de esa carpeta.
- Sin probar: ventana nativa de Tauri, macOS y el recorrido real desde la interfaz hasta Apache y Vite.

## MCP M2 — núcleo de operaciones (tarea 5, 7 de diciembre de 2026)

Verificado en Linux (entorno en la nube, Rust 1.97 con `--ignore-rust-version`; CI usa 1.100.1):

- `cargo fmt --check` y `cargo clippy --all-targets -- -D warnings`: sin avisos.
- `cargo test --lib`: 153 correctas, 0 fallidas, 48 ignoradas.
- Prueba real: plan aprobado → Vite → dominio proxy en Apache del sistema → respuesta HTTP → detención con puertos libres. También pasan las pruebas reales de dominio estático y proxy.
- La aprobación de esa prueba se hace llamando al método local; no hay botón todavía.

Sin probar: Windows (no se compiló), macOS, ventana nativa, un cliente MCP real usando las herramientas nuevas, PostgreSQL y llavero (sin cambios, pruebas no repetidas).

## MCP M2 — aprobación en la interfaz y aceptación (tarea 6, 7 de diciembre de 2026)

Verificado en Linux (entorno en la nube; Rust 1.97 con `--ignore-rust-version`, CI usa 1.100.1):

- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`: sin avisos.
- `cargo test --lib`: 154 correctas, 0 fallidas, 49 ignoradas.
- 14 de 14 pruebas reales de dominios, entornos y MCP con Apache 2.4.58, PHP 8.3 y Vite desechables.
  Incluye un cliente JSON-RPC propio por el transporte stdio y el puente Unix: planificar, esperar,
  aprobar, aplicar dos veces, abrir la URL, detener con aprobación y revocar.
- Vitest 166 de 166, ESLint, `npm run build`, 20 pruebas de scripts y reglas de PR: correctos.
- Playwright con Chrome sobre IPC simulado: 26 de 26 y `tests/acceptance` 188 de 188
  (con `--fully-parallel`; en serie tarda más de 10 minutos, por eso antes se interrumpió).

La aprobación de las pruebas reales llama al mismo método que la interfaz, sin ventana nativa.
Sin probar: macOS, ventana de Tauri, la aplicación empaquetada como servidor MCP con un cliente
real, compilación Windows, y las integraciones de PostgreSQL, MySQL, MongoDB y llavero.
No hubo revisión independiente ni se creó el PR.

## Consolidación y auditoría de entrega — 8 de diciembre de 2026

Verificado en macOS Apple Silicon con Rust 1.100.1, Node 22.23.2 y recursos
desechables; no se usaron bases personales ni se modificó hosts:

- Rust: 162 correctas, 50 ignoradas por exigir integraciones explícitas.
- Runtimes, incluyendo las ignoradas: 14 correctas; Vite real, Host, WebSocket,
  caída del padre, cambio de configuración WebSocket y sustitución de listener.
- Dominios, incluyendo las ignoradas: 42 correctas con Apache/PHP y proxy a Vite.
- MCP M2 nativo: plan aprobado mediante el método local → Vite → Apache →
  respuesta HTTP → detención. La ventana empaquetada y cuentas externas de IA
  siguen sin certificar.
- Interfaz: 169 correctas. Se conserva una operación activa aunque haya más de
  20 entradas recientes; una URL histórica no se presenta como disponibilidad actual.
- Playwright/Chrome completo: 214 correctas en 4,4 minutos con cuatro workers y
  `--fully-parallel`, sobre IPC simulado. Se conservan los fallos esperados que
  documentan brechas; el resultado no certifica esas funciones como implementadas.
- Scripts: 22 correctas, con rechazo de artefactos corruptos, rutas inválidas,
  duplicados y metadatos de otro commit para GitHub Packages.
- ESLint, build de producción y Clippy estricto correctos. Los resultados de CI y
  de los instaladores definitivos se registrarán al publicar; estas pruebas no los sustituyen.

Correcciones: recetas ligadas al contenido del proveedor; comprobación pasiva antes
de ejecutarlo; proxy ligado a la salud de su instancia; validación de WebSocket
resuelto; índices estáticos sin symlinks; exclusión antes de persistir recetas;
compensación por generación del recurso y controles de revocación bajo bloqueo.
El Apache empaquetado incorpora y verifica `mod_proxy_http`; cambia su receta y
se invalida el caché de compilación anterior. HTTPS permanece en diseño.

La primera CI de esta consolidación detectó una expectativa M1 desactualizada en
`test-mcp.mjs` (7 herramientas en vez de las 12 de M2). Se actualiza para comprobar
los nombres y el rechazo de inspección, planes, aplicación, detención y operaciones
ajenas. Su regresión usa un servidor stdio simulado; no sustituye el ejecutable
nativo de CI. La suite MCP local pasó 35 pruebas y dejó 6 integraciones explícitas.

En macOS, el roundtrip temporal del almacén seguro pasó; el cliente del ejecutable
independiente se agotó cargando la credencial del llavero (antes de `initialize`).
No se presenta esa prueba como aprobada: falta aceptación del acceso al llavero
entre los ejecutables y del cliente externo contra la aplicación empaquetada.

Tras corregir esa expectativa, el cliente independiente sí pasó en Linux con
almacén nativo y ejecutable real. La siguiente comprobación encontró otro contrato
de smoke antiguo: el mensaje del supervisor no enviaba el nuevo campo obligatorio
`php`. Se fija a `false` para su fixture HTML estático. En macOS se reprodujo el
fallo antes del cambio y pasó después con el binario real: HTTP, cierre por EOF,
terminación de Apache y conservación de un listener ajeno.
