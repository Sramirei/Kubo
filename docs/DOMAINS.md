# Dominios locales

## Tipos de sitio

El campo **Tipo de sitio** admite tres opciones. Diseño en el [ADR 0018](adr/0018-project-recipes-and-domain-targets.md).

- **PHP** (predeterminado): el comportamiento descrito en este documento.
- **Sitio estático**: publica la carpeta compilada que elijas (por ejemplo `dist/`), que necesita `index.html` y no puede contener `package.json`. La opción SPA sirve `index.html` en rutas desconocidas. Solo requiere Apache.
- **Proxy a un proyecto**: reenvía a un proyecto Vite registrado e iniciado por Kubo; no admite destinos arbitrarios. En **Proyectos → Entorno** activa **Publicar con un dominio de Kubo** con el mismo nombre y puerto, inicia el proyecto y después el dominio. Mientras el dominio lo use, el proyecto no se puede detener. Requiere `mod_proxy_http`, incorporado al empaquetado de 0.3.0-alpha.3; los componentes antiguos necesitan un paquete nuevo.

## Integración de detección (candidata, 2026-12-07)

La detección es independiente del registro de dominios propios: un error del
registro no impide consultar ni repetir la búsqueda. Lee `hosts` de forma
incremental (máximo 8 MiB), configuraciones de hasta 1 MiB y como máximo 256
entradas por carpeta/proveedor de configuración. Retiene hasta 500 dominios y
avisa cuando alcanza un presupuesto. Las carpetas públicas detectadas de más
de 4096 bytes se omiten; la incorporación requiere elegir una carpeta válida.
Valet/Herd con configuración demasiado grande o JSON inválido se omite con aviso.

La importación crea una configuración separada de Kubo en otro puerto; conserva
las configuraciones y los procesos de la herramienta de origen. No equivale a
adoptar su servicio. Los formatos avanzados (`Include`, variables y configuraciones
dinámicas) requieren revisión manual. Ver resultados actuales en VALIDATION.md.

El módulo `src-tauri/src/domains` permite registrar una carpeta PHP, generar un virtual host Apache propio de Kubo y ejecutar una instancia separada en `127.0.0.1` con puerto no privilegiado. La vista React está en `src/features/domains/DomainWorkspace.tsx`. Está integrado con App, comandos IPC tipados y permisos exclusivos de la ventana local; el cierre normal de Tauri llama shutdown para parar únicamente sus procesos.

## Uso

1. Disponer de Apache 2.4 y mod_php compatibles. La detección contempla XAMPP macOS/Linux, Apache del sistema en Linux y rutas Homebrew ARM/Intel; no instala componentes. Presencia de binarios no demuestra compatibilidad: esta se valida al iniciar.
2. Crear un dominio como `mi-app.localhost`, elegir la carpeta del proyecto PHP o HTML y un puerto libre entre 1024 y 65535.
3. Si `public/` contiene `index.php`, `index.html` o `index.htm`, se publica esa carpeta. Si no, se necesita una de esas entradas en la carpeta seleccionada. Laravel/Symfony reconocidos sin `public/index.php` se rechazan. Composer, extensiones, base de datos y configuración del proyecto deben estar preparados previamente por su propietario.
4. Iniciar. Kubo comprueba sintaxis Apache y ejecución PHP antes de mostrar **PHP listo**. Una petición de sonda con `Host: mi-app.localhost:<puerto>` debe producir un cuerpo exacto calculado por PHP; una página con código fuente PHP o solo un puerto abierto no basta.
5. Pulsar Abrir en navegador para `http://mi-app.localhost:<puerto>/` en un navegador compatible. La resolución especial de `.localhost` puede variar fuera del navegador; la sonda Host directa no prueba el resolver del SO.
6. Detener y, si corresponde, eliminar la configuración. Se conservan todos los archivos del proyecto. Cerrar Kubo ejecuta `shutdown()` para terminar sus procesos. Cada Apache tiene además un supervisor propio conectado por una tubería: al morir la app, EOF inicia la parada del grupo Apache. La regresión con SIGKILL está verificada en macOS; Linux requiere la corrida de CI.

Con el tipo **PHP**, los proyectos HTML usan el proveedor Apache/mod_php y su sonda PHP. Los tipos estático y proxy solo necesitan Apache.

La app ejecuta código PHP con los permisos del usuario. Publica solo proyectos confiables. Las reglas `.htaccess` de front controller se conservan, sin escribirlas. El acceso queda limitado a loopback; el nombre Host diferente se rechaza con 421. No se ofrece HTTPS ni ejecución en 80/443.

## Valores de PHP por dominio

El botón **PHP** de un dominio detenido ajusta memoria (16–4096 MB), subida máxima
(1–2048 MB; `post_max_size` queda 8 MB por encima), tiempo de ejecución
(1–3600 s), mostrar errores y zona horaria. Se aplican solo a ese dominio, con
`php_admin_value` en mod_php o en su pool PHP-FPM propio, y se guardan en
`<dominio>/php-settings.json`. El `php.ini` del proveedor no se modifica y
**Volver a los del proveedor** elimina el archivo. La aplicación sobre un sitio en
marcha se verificó con Apache y mod_php; PHP-FPM propio solo tiene prueba de la
configuración generada.

## Archivos y compatibilidad de `.htaccess`

Además de archivos ocultos, manifiestos de dependencias y carpetas internas,
Kubo deniega por defecto archivos con extensiones de respaldo/base local
(`.sql`, `.sql.gz`, `.sqlite`, `.db`, `.bak`, `.backup`, `.old`, `.orig`,
`.save`, `.swp`, `.swo`, `~`) y claves (`.pem`, `.key`, `.p12`, `.pfx`).
No identifica secretos de nombre arbitrario ni impide que el código PHP del
proyecto los publique. Usa una raíz pública preparada y proyectos confiables.

La configuración admite `AuthConfig`, `Indexes`, `FileInfo`, `Limit` y opciones
incluido `MultiViews` en `.htaccess`. Los módulos de autenticación básica,
compatibilidad de acceso, variables, cabeceras, expiración, filtros, compresión
y negociación se cargan si están presentes en el proveedor seleccionado; no
se descargan módulos ni se incluye su configuración global. Las directivas de
módulos ausentes siguen produciendo un error visible en los logs. No se ignoran
reglas de acceso no reconocidas. Ver [AllowOverride de Apache](https://httpd.apache.org/docs/2.4/mod/core.html#allowoverride).

Se declaran también tipos MIME para GIF, módulos JavaScript `.mjs` y fuentes
TTF/OTF/WOFF, además de los formatos ya existentes.

## Dominios detectados y edición

La sección **Detectados en tu equipo** lista sitios que ya existen fuera de Kubo. Lee, sin modificar nada, el archivo `hosts` y las configuraciones de Apache, Nginx y Valet/Herd de estas ubicaciones:

| Plataforma | Ubicaciones leídas |
| --- | --- |
| macOS | `/etc/hosts`; XAMPP, MAMP y Homebrew (`httpd-vhosts.conf`); `/etc/apache2/extra`; Nginx de Homebrew (`servers/`); Valet (`~/.config/valet`) y Herd |
| Linux | `/etc/hosts`; `/opt/lampp`; `/etc/apache2/sites-enabled`; `/etc/httpd/conf.d`; `/etc/nginx/sites-enabled` y `conf.d`; Valet |
| Windows | `hosts` de Windows; `C:\xampp\apache\conf\extra\httpd-vhosts.conf`; Laragon (`sites-enabled` de Apache y Nginx) |

Cada fila muestra nombre, carpeta pública, puerto y origen. **Origen** lista los archivos leídos. **Importar** abre el formulario de creación con los datos detectados y un puerto libre; desde entonces el dominio es de Kubo y se puede iniciar, detener, editar, ver sus logs, ajustar su PHP y eliminar. Los dominios con terminación distinta de `.test` o `.localhost` se importan como `<nombre>.localhost`. Los ya gestionados no se repiten: se cuentan al pie. Kubo no edita los archivos ajenos; las razones están en el [ADR 0017](adr/0017-detected-local-domains.md).

**Editar** (dominio detenido) cambia tipo de sitio, carpeta o proyecto, puerto y proveedor. El nombre no cambia: para renombrar se crea otro dominio y se elimina el anterior. Los cambios se aplican al iniciar de nuevo.

En Windows solo funciona la detección; importar y editar dependen de los dominios gestionados, aún no disponibles allí. No se resuelven `Include` de Apache ni de Nginx, y solo se leen los archivos de primer nivel de las carpetas listadas.

## `.test` y consentimiento

Una configuración `.test` puede arrancar Apache y pasar la sonda PHP mientras sigue
pendiente de resolución. **Resolución** muestra la línea propuesta y **Aplicar
resolución** pide autorización al sistema (macOS: diálogo de administrador; Linux:
`pkexec`). Cuando la línea marcada existe, el mismo diálogo ofrece **Quitar
resolución**. Diseño, controles y límites en
[ADR 0015](adr/0015-consented-hosts-resolution.md).

Las entradas ajenas no se modifican; una incompatible (incluida `::1`, porque este
Apache escucha solo IPv4) se marca como conflicto. En AppImage u otros casos sin
elevación, aplica a mano la línea mostrada. La URL conserva el puerto:
`http://mi-app.test:8088/`.

El diálogo nativo de autorización en macOS y Linux **todavía no se ha probado**;
las pruebas cubren la transformación y escritura sobre archivos temporales.

## Archivos y procesos

El coordinador proporciona una carpeta exclusiva `<app_data_dir>/domains` a `DomainManager::new`. Se rechazan enlaces simbólicos en su ruta/configuración; no elegir un directorio de proyectos ni de XAMPP como almacén.

```text
domains/
  domains.json
  <dominio>/
    httpd.conf
    httpd.pid       # temporal, creado por Apache propio
    health/index.php
    php-temp/       # sesiones y temporales propios; datos no vacíos se conservan al quitar configuración
```

`domains.json` se limita a 128 KiB, 32 dominios y puertos únicos, se valida al leer y se sustituye atómicamente mediante tempfile existente. No guarda PID ni credenciales. La corrupción devuelve un error; no se oculta con datos simulados ni lista vacía. Iniciar vuelve a canonicalizar y comparar la carpeta pública para no usar una configuración obsoleta.

La configuración propia define ServerName, DocumentRoot, Directory, Alias de salud, Listen y módulos. No incluye la configuración de XAMPP/sistema. Se conserva el archivo propio anterior si `httpd -t` rechaza el candidato. Se redirigen `error_log` PHP a `/dev/stderr` (buffer acotado) y `session.save_path`, `upload_tmp_dir`, `sys_temp_dir` a `php-temp/` propio. Así no se heredan las rutas de escritura predeterminadas de XAMPP. Si contiene sesiones u otros datos al eliminar, la carpeta se conserva; solo se elimina vacía. La versión/mod_php de XAMPP se usa desde su instalación existente, sin descargar ni copiar binarios.

Apache se ejecuta en primer plano, sin shell y con entorno limpio, dentro del grupo privado de un supervisor del mismo ejecutable. Kubo retiene el `Child` del supervisor y su tubería stdin; Apache no hereda esa tubería. EOF solicita SIGTERM y después la terminación del grupo completo, incluidos trabajadores. El supervisor mantiene anclada la identidad del grupo mientras termina y el cierre normal espera al hijo directo. Nunca se adoptan PIDs de archivos, puertos ni servicios del sistema. Ver [ADR 0009](adr/0009-domain-process-supervisor.md). Las salidas se drenan en un anillo de 16 KiB de bytes por proceso (la conversión UTF-8 puede añadir caracteres de sustitución), sin crecimiento de archivos de logs. Los logs se pierden al cerrar Kubo. Las instancias y errores no se reinician automáticamente al abrir la app.

## API de integración

`domains::DomainManager` mantiene un mutex interno. Gestionar un `Arc<DomainManager>` en Tauri y usar `spawn_blocking` para las operaciones de disco/proceso. Conservar un error de inicialización en el estado y devolverlo a la UI, sin abortar la aplicación completa por un registro corrupto.

| IPC esperado por `client.ts` | API Rust | Resultado |
| --- | --- | --- |
| `domain_providers` | `domains::providers()` | `Vec<DomainProvider>` |
| `domain_list` | `manager.list()` | `Result<Vec<DomainStatus>, String>` |
| `domain_detect` | `manager.detect()` / `domains::detect_unmanaged()` | `Result<DetectionReport, String>` |
| `domain_update` `{ domain, input }` | `manager.update(&domain, input)` | `Result<DomainStatus, String>` |
| `domain_create` `{ input }` | `manager.create(input)` | `Result<DomainStatus, String>` |
| `domain_start` `{ domain }` | `manager.start(&domain)` | `Result<DomainStatus, String>` |
| `domain_stop` `{ domain }` | `manager.stop(&domain)` | `Result<DomainStatus, String>` |
| `domain_remove` `{ domain }` | `manager.remove(&domain)` | `Result<(), String>` |
| `domain_logs` `{ domain }` | `manager.logs(&domain)` | `Result<String, String>` |
| `domain_resolution_plan` `{ domain }` | `manager.resolution_plan(&domain)` | `Result<ResolutionPlan, String>` |
| `domain_resolution_apply` `{ domain, action, revision }` | `manager.apply_resolution(…)` | `Result<ResolutionPlan, String>` |
| `domain_pick_project` | diálogo nativo existente, selección de carpeta | `Result<Option<String>, String>` |

`DomainInput` usa JSON camelCase: `{ domain, projectPath, port, providerId, target? }`; `target` es `{ kind: 'php' }` (predeterminado), `{ kind: 'static', spa }` o `{ kind: 'proxy', projectId }`. `DomainStatus` contiene `{ config, state, url, resolution, error }`. `state`: `stopped`, `php_ready`, `ready` (estático o proxy), `error`. Fallos operativos de inicio retornan **Ok con state=error** para preservar evidencia visible en lista; errores de petición/registro retornan Err. `php_ready` refleja la prueba de arranque y la existencia del proceso; no se repite la petición PHP con cada actualización para no hacer tráfico a la aplicación. La lista detecta salida del Child.

`resolution`: `browser_localhost`, `hosts_entry_present`, `hosts_entry_required`, `hosts_conflict`. No mezclarla con el estado del servidor. El frontend oculta el enlace cuando falta resolución o existe conflicto.

Registrar los nueve comandos en `generate_handler!`, en el AppManifest de `build.rs` y en los permisos de la capability local. Conectar el diálogo de carpeta por backend con `tauri-plugin-dialog` existente; no se necesitan nuevas dependencias frontend. Invocar `manager.shutdown()` en el handler de salida Tauri aceptada; terminar el proceso del SO no garantiza ejecutar Drop. El método también se puede usar para cierre explícito. `Drop` de cada proceso ofrece una protección adicional.

App importa `DomainWorkspace`, lo muestra en Dominios locales y pasa `query` para filtrar por nombre, carpeta o puerto. El componente no dibuja otro h1. Eliminar el placeholder histórico de esa sección y ajustar el buscador. La vista web rechaza llamadas al sistema de forma explícita. Las pruebas UI usan un cliente inyectable y no son evidencia de IPC nativo.

## Validación 2026-11-29

En macOS, sobre XAMPP ya instalado: `Apache/2.4.56`, `PHP 8.2.4`, mod_php existente. Las pruebas se ejecutaron en un proyecto temporal exclusivo, sin modificar proyectos de usuario, `/etc/hosts`, archivos de XAMPP ni servicios externos.

- Smoke real: configuración `httpd -t`, arranque separado, sonda PHP con Host, GET a app temporal devuelve `REAL-PHP-42`, parada libera puerto, conflicto con listener externo no lo detiene, eliminación conserva proyecto.
- Smoke real de rutas y acceso: front controller `.htaccess` responde a `/framework/route`, `.env` devuelve 403 sin filtrar contenido, Host ajeno devuelve 421 y `shutdown()` libera el puerto. Una advertencia PHP llega al buffer propio y una sesión genera su archivo en `php-temp/` propio.
- Pruebas unitarias: validación de dominios/rutas, public root y symlink externo, registro sin propiedad PID, detección de conflictos hosts, comparación exacta de cuerpo PHP/status, buffer de logs acotado y plan `.test` no aplicado.
- UI: alta, selección de carpeta, inicio/parada, bloqueo de eliminar mientras corre, confirmación y preservación del proyecto, errores, plan explícitamente no aplicado y rechazo fuera de Tauri.

Para verificar el módulo dentro del crate integrado:

```sh
cargo test --manifest-path src-tauri/Cargo.toml domains::tests
cargo test --manifest-path src-tauri/Cargo.toml domains::tests::real_ -- --ignored --nocapture
npx vitest run src/features/domains/DomainWorkspace.test.tsx
npx eslint src/features/domains --max-warnings 0
npm run build
```

El módulo está conectado al crate Tauri, sus comandos/permisos y la navegación.
Los smoke anteriores se repitieron contra el crate integrado, además del harness
inicial. Abrir en navegador usa IPC con el nombre del dominio registrado; Rust
revalida estado/resolución y ejecuta el abridor del SO mediante argumentos, sin shell.
No admite URLs arbitrarias desde JavaScript. El cierre normal llama shutdown.
Linux, Homebrew, otros Apache/mod_php, interacción nativa completa, resolución real
del navegador y edición privilegiada requieren evidencia adicional. CI prepara
Apache/mod_php en Linux y las pruebas reales, sin instalar componentes en el equipo
personal. Ver [validación integrada](VALIDATION.md).

## Regresión de cierre forzado — 2026-12-01

En macOS/XAMPP pasaron seis integraciones Apache reales, incluidas la muerte de
un padre con SIGKILL durante una petición PHP lenta y la pérdida de la tubería
privada. El puerto quedó libre, el trabajador no completó la respuesta y un
listener ajeno siguió activo. El proyecto se conservó. Los dos entrypoints
internos de test son auxiliares del harness, no pruebas funcionales adicionales.

`node scripts/test-domain-supervisor.mjs` usa el ejecutable debug compilado,
una configuración Apache temporal y HTTP real para comprobar el modo interno
previo a Tauri y su parada por EOF. No es un recorrido visual por la ventana.
El script requiere un proveedor existente de su lista y no instala componentes.
Linux tiene ambos pasos configurados en CI; no se ha ejecutado aquí.
