# Versión 0.3.0-alpha.1

Primera prerelease conjunta: DMG (macOS ARM 15+), DEB (Ubuntu 22.04/24.04 x64) y
EXE (Windows x64, vista previa). Descárgalos de
[Releases](https://github.com/Sramirei/Kubo/releases) cuando aparezca publicada;
[notas](releases/0.3.0-alpha.1.md). Los pasos de las secciones siguientes valen
cambiando el número de versión. Las secciones anteriores quedan como historial.

# Windows — preview publicado 0.2.0-alpha.2

[Descargar instalador Windows x64](https://github.com/Sramirei/Kubo/releases/download/v0.2.0-alpha.2/Kubo_0.2.0-alpha.2_x64-setup.exe)
· [Notas, checksum y procedencia](https://github.com/Sramirei/Kubo/releases/tag/v0.2.0-alpha.2).
Descarga el EXE y ábrelo desde Windows. Es un preview sin firma, aceptado en
Windows Server 2022; Windows 11 real sigue pendiente. macOS/Linux conservan
sus instaladores 0.2.0-alpha.1. [Pruebas de publicación](VALIDATION.md).

Preparación y alcance del paquete de prueba:

Se añade un flujo independiente **Windows installer preview** para NSIS `.exe`
x64 por usuario. La plataforma objetivo es Windows 11; la aceptación automatizada
se ejecuta en Windows Server 2022 y no certifica Windows 11. Las descargas de
macOS/Linux `0.2.0-alpha.1` siguen disponibles como DMG y DEB.

El [preview verificado de Windows](https://github.com/Sramirei/Kubo/actions/runs/47549406438)
pasó instalación, diagnóstico, apertura/cierre y desinstalación conservando datos
en el runner. Descarga y descomprime su artefacto `installer-windows-x64-preview`
y abre `Kubo_0.2.0-alpha.2_x64-setup.exe` desde Windows. Es una compilación sin
firma para pruebas; no implica aceptación de Windows 11 ni del stack propio.

El artefacto `installer-windows-x64-preview` del workflow contiene el instalador,
SHA256 y `BUILD-windows.json` con commit y ejecución. Su identidad de prueba no
autoriza modificar una release pública de la misma versión. WebView2 usa un
bootstrapper incrustado; si falta el runtime se necesita conexión.

Esta entrega porta la aplicación y el diagnóstico de ejecutables `.exe`. La
preparación de servidores propios, dominios gestionados y puente MCP siguen
indisponibles en Windows y se comunican explícitamente. No instala Apache/PHP,
MySQL o PostgreSQL ni controla instalaciones XAMPP/Laragon existentes. El uso de
bases de datos conserva sus adaptadores y necesita aceptación por motor.

Desde un entorno de desarrollo Windows con los [prerrequisitos Tauri](https://v2.tauri.app/start/prerequisites/):

```powershell
npm ci
npm run tauri -- build --bundles nsis --ci
```

La configuración específica se carga de `src-tauri/tauri.windows.conf.json`.
No se necesitan Rust/Node/Build Tools para usar el instalador terminado.
Consulta el estado realmente ejecutado en [VALIDATION.md](VALIDATION.md).

# Instaladores de prueba 0.2.0-alpha.1

La prerelease se prepara con `.deb` para Ubuntu22.04/24.04 x86_64 y `.dmg` para
macOS Apple Silicon15+. Consulta [TESTING](TESTING.md), las notas de versión y
[VALIDATION](VALIDATION.md) para resultados reales. En Linux se incluyen los tres
componentes (Apache/PHP, MySQL y PostgreSQL) y sus bibliotecas privadas: el primer
inicio no necesita descargar servidores ni compilar. La instalación del `.deb`
resuelve las dependencias de escritorio mediante el instalador de paquetes del SO.

Linux x86_64 requiere glibc2.35+; no se ofrece ese paquete para Alpine/musl ni ARM.
No se publica RPM/AppImage hasta aceptar esos formatos. macOS conserva descarga
inicial de MySQL/PG y Apache/PHP incluido. La base MySQL elegida no es MariaDB.

Los apartados siguientes conservan el funcionamiento y la evidencia local B2;
el estado Linux de la prerelease se registra en la sección más nueva de VALIDATION.

# Instalar Kubo y preparar el entorno

El objetivo es que una persona con un computador nuevo instale Kubo y prepare
Apache/PHP y una base de datos desde la interfaz, sin instalar XAMPP, Homebrew,
Docker ni un compilador, y sin escribir comandos. B2 implementa ese flujo para
macOS Apple Silicon 15 o posterior. Todavía no es una release pública firmada ni
se ha probado en una VM limpia; ver [VALIDATION](VALIDATION.md).

## Primera apertura

1. Abre la aplicación Kubo. El asistente selecciona **Apache/PHP y MySQL**;
   puedes añadir PostgreSQL o cambiar la selección.
2. Revisa versiones, tamaños, licencias, origen, carpeta privada y puertos.
   Apache/PHP viene incluido. MySQL y PostgreSQL requieren internet durante
   esta preparación; después los servidores funcionan localmente sin internet.
3. Escribe una contraseña administrativa para las bases nuevas y acepta
   explícitamente la instalación. Kubo verifica SHA256, extrae, comprueba los
   ejecutables, inicializa datos propios y arranca los servicios seleccionados.
4. Al terminar, ve a **Inicio → Instancias propias de Kubo**. Puedes detener,
   iniciar, reiniciar, consultar logs y abrir el sitio PHP inicial. «Conectar»
   prepara la conexión al editor del motor; introduce la contraseña elegida.
   MySQL utiliza root; PostgreSQL muestra el usuario local de su instancia.

**Más tarde** permite seguir sin instalar. El mismo instalador queda en
**Catálogo**. Repetirlo conserva los servicios, puertos, datos y contraseñas
preparados. No actualiza ni migra automáticamente una instancia existente.

Si cancelas, se limpia la descarga/extracción no publicada. Se conservan paquetes
ya verificados y datos inicializados; los servicios que arrancó ese trabajo se
detienen cuando corresponde. Si falla la inicialización, la instancia incompleta
y su puerto permanecen registrados en Inicio. El error explica cómo elegir otro
puerto para reintentar; no se reinicializan ni borran archivos previos.

## Aislamiento y convivencia

Todo queda dentro de la carpeta de datos de Kubo, en `components` y `services`,
con permisos privados. No se necesita sudo, no se modifica hosts y no se copian
bases de XAMPP/Laragon/Postgres.app. Si ya existen servidores, puedes conectarte
con tus credenciales desde Bases de datos; el instalador crea sus propias
instancias y detecta conflictos de puerto. Se permiten puertos altos; el puerto
5432 personal queda expresamente excluido de las instancias gestionadas.

No se almacena la contraseña del asistente en configuración, logs ni argumentos.
La conexión automática posterior, si se solicita por separado, usa el mecanismo
de credenciales del editor y su consentimiento propio.

## Matriz y límites actuales

| Plataforma | Instalación del stack |
|---|---|
| macOS Apple Silicon 15+ | Implementada; aceptación real en host macOS 26.4.1 con raíces temporales |
| macOS Intel | Sin catálogo de bases habilitado ni aceptación real; pendiente |
| Linux | Sin paquetes de instalación habilitados; detección/conexiones previas continúan |
| Windows/Laragon | No validado |

MariaDB existente puede abrirse en el editor MySQL/MariaDB; **este asistente instala
MySQL, no MariaDB**. No hay actualizador, desinstalador de componentes ni pausa
arbitraria de servidores. Los respaldos PostgreSQL todavía necesitan que el
resolver encuentre herramientas compatibles; su descubrimiento desde componentes
privados en una máquina limpia queda pendiente de aceptación. No se anuncia
paridad completa con XAMPP o phpMyAdmin.

## Construcción por contribuidores

`npm run stack:build` verifica fuentes y construye Apache/PHP en `.kubo-build`.
La compilación Tauri ejecuta ese paso automáticamente antes de empaquetar macOS.
Los archivos generados no se añaden a git. Se incluyen el tar verificado y sus
avisos en `Kubo.app/Contents/Resources/resources/stack`.
El usuario final recibe esos binarios; nunca ejecuta el script de construcción.
Las demás plataformas informan que el instalador no está disponible y no reciben
paquetes inventados. Los paquetes de release necesitan firma/notarización y la
prueba de máquina limpia antes de publicación.
