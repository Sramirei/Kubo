# ADR 0014 — Instalador Windows independiente

Fecha: 2026-12-05. Alcance aprobado por el propietario: añadir Windows sin romper
la distribución de macOS y Linux.

Se mantiene Tauri 2/Rust/React. La primera plataforma objetivo es Windows 11 x64,
con NSIS `.exe` por usuario y WebView2 Evergreen mediante bootstrapper incrustado.
Si falta WebView2 se necesita conexión; no se promete instalación offline completa.
MSI y ARM64 se aplazan. El build nativo usa MSVC en un runner Windows; no se añade
compilación cruzada ni se instalan toolchains en el Mac del propietario.

El workflow Windows genera artefactos de prueba con checksum y commit identificable.
Es independiente de `Prepare installers`: no cambia sus requisitos DMG/DEB, no
publica releases ni modifica `0.2.0-alpha.1`. La futura publicación multiplataforma
deberá ampliar expresamente la matriz y el verificador tras la aceptación Windows.

Se habilita `keyring/windows-native`, sin fallback en texto plano. `windows-sys`
se declara solo para Windows para sondas Win32: procesos suspendidos, Job Objects
con kill-on-close, entorno reducido, timeout y salida acotada. macOS/Linux siguen
usando sus sondas, permisos, supervisores y almacenes existentes.

En esta entrega no se portan los supervisores Unix ni el transporte privado MCP.
Windows rechaza su inicialización/activación antes de crear directorios o ejecutar
procesos propios. El Catálogo explica que los componentes no están disponibles.
Las conexiones a servidores existentes y SQLite conservan sus módulos; necesitan
aceptación nativa por plataforma, sin inferirla de una compilación satisfactoria.

El siguiente incremento adaptará paquetes y control seguro de Apache/PHP, MySQL
y PostgreSQL. No se reutiliza PHP-FPM Unix como si existiera en Windows, no se
adoptan servicios XAMPP/Laragon y no se modifican hosts o reglas de firewall.

Referencias: [instaladores Tauri](https://v2.tauri.app/distribute/windows-installer/),
[keyring 3.6.3](https://docs.rs/keyring/3.6.3/keyring/),
[Job Objects de Windows](https://learn.microsoft.com/en-us/windows/win32/procthread/job-objects).
