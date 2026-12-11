# Instalar Kubo 0.3.0-alpha.3

[Descargas y checksums](https://github.com/Sramirei/Kubo/releases/tag/v0.3.0-alpha.3)
· [Notas](releases/0.3.0-alpha.3.md) · [Pruebas realizadas](VALIDATION.md).
Es una alpha sin firma; Windows es una vista previa. No requiere una cuenta,
Docker, Node, Rust ni compiladores para usar el instalador terminado.

## Descargar y abrir

| Sistema | Paquete | Alcance |
|---|---|---|
| macOS 15+ Apple Silicon | `Kubo_0.3.0-alpha.3_aarch64.dmg` | Aplicación y stack privado |
| Ubuntu 22.04 / 24.04 x86_64 | `Kubo_0.3.0-alpha.3_amd64.deb` | Aplicación y stack privado |
| Windows x64 | `Kubo_0.3.0-alpha.3_x64-setup.exe` | Aplicación y diagnóstico; sin stack propio ni MCP |

En macOS abre el DMG y copia Kubo a Aplicaciones. El paquete no está firmado ni
notarizado: las restricciones de apertura del sistema siguen aplicando. En Ubuntu
abre el DEB con el instalador de paquetes; este resuelve las dependencias de
escritorio y puede pedir autorización del sistema. En Windows abre el EXE; instala
por usuario. El bootstrapper de WebView2 necesita internet si falta ese runtime.

`SHA256SUMS.txt`, `BUILD.json` y `BUILD-windows.json` identifican los instaladores.
Los mismos seis archivos se distribuyen en
[Packages](https://github.com/Sramirei/Kubo/pkgs/container/kubo-installers) como
artefacto OCI, no como imagen ejecutable. `PACKAGES.json` registra su digest;
`RECOVERY.json` distingue el commit original del build y el publicador.

No se ofrecen instaladores Mac Intel, Linux ARM, RPM ni AppImage aceptada. Linux
requiere glibc 2.35+; el DEB no está destinado a Alpine/musl. Windows Server 2022
es el runner probado: todavía falta aceptación en Windows 11 físico.

## Preparar servidores en macOS y Ubuntu

1. Abre Kubo. El asistente propone **Apache/PHP y MySQL**; PostgreSQL es opcional.
2. Revisa versiones, licencias, origen, carpeta privada y puertos.
3. Elige contraseñas para las bases nuevas y acepta la preparación. Kubo verifica
   SHA256, extrae y comprueba los ejecutables, inicializa sus datos y arranca los
   servicios elegidos.
4. En **Inicio → Instancias propias de Kubo** puedes iniciar, detener, reiniciar,
   consultar logs y abrir el sitio PHP inicial. **Conectar** prepara el formulario
   del editor; introduce la contraseña elegida. MySQL usa `root`; PostgreSQL
   muestra el usuario local de su instancia.

Ubuntu incluye Apache/PHP, MySQL y PostgreSQL con bibliotecas privadas: no descarga
ni compila esos servidores al primer inicio. macOS incluye Apache/PHP y descarga
MySQL/PostgreSQL seleccionados durante la preparación. Después funcionan localmente.

**Más tarde** permite omitir el asistente. Puedes retomarlo desde **Catálogo**.
No instala XAMPP, Homebrew ni servidores globales. MariaDB existente se conecta
mediante el editor MySQL/MariaDB; el catálogo instala MySQL, no MariaDB.

Las instancias viven en `components` y `services` dentro de los datos privados de
Kubo. No copian bases ni cambian configuraciones de otros productos. Los puertos
ocupados se rechazan; las instancias propias usan puertos altos y excluyen el 5432
personal. No hay autoarranque de servicios por abrir la app.

Repetir la preparación conserva datos y contraseñas existentes; no actualiza ni
migra instancias automáticamente. Cancelar limpia descargas/extracciones que aún
no se publicaron y detiene los servicios que corresponden a ese trabajo. Los datos
ya inicializados se conservan. Un error de inicialización puede dejar registrada
una instancia incompleta: revisa el diagnóstico y elige otro puerto para reintentar;
Kubo no borra archivos previos para resolverlo.

La contraseña del asistente no se almacena en configuración, logs ni argumentos.
Recordar una conexión y reconectarla automáticamente requiere el consentimiento
separado del editor y su almacén seguro.

## Usar lo que ya existe

El diagnóstico detecta instalaciones compatibles. Puedes reutilizar proveedores
para instancias propias y conectar a bases locales existentes con tus credenciales.
No adopta procesos externos ni descubre sus contraseñas; su aplicación original
continúa controlándolos. Los perfiles y su almacenamiento seguro se describen en
[bases de datos](DATABASES.md).

En **Dominios locales** puedes ver sitios detectados e importarlos. Los dominios
propios permiten PHP, carpetas estáticas con fallback SPA opcional y proxy a Vite.
`.localhost` funciona sin modificar hosts; `.test` requiere autorización explícita
del sistema. Las URL conservan el puerto. [Guía](DOMAINS.md).

## Proyectos y agentes

Registra la carpeta en **Proyectos**. En macOS/Linux, Kubo puede arrancar recetas
directas de Vite con Node 22.12+ y Vite 8 ya instalados en el equipo/proyecto. No
instala `node_modules` ni ejecuta comandos arbitrarios. PHP y carpetas ya compiladas
se publican con Apache. Otros frameworks y runtimes quedan pendientes.

En **Configuración → Agentes de IA** puedes activar MCP, compartir recursos y
exportar configuración para clientes compatibles. Cada plan de iniciar/publicar/
detener exige permiso y aprobación local. Kubo debe permanecer abierto.
[Conexión, herramientas y límites MCP](MCP.md).

## Límites de esta entrega

Sin HTTPS, URLs sin puerto, firma/notarización ni actualizador. No hay instalación
de MariaDB ni actualización/desinstalación de componentes desde el catálogo. El
flujo empaquetado MCP M2 con cuentas reales de Codex/Claude y los permisos nativos
siguen pendientes de aceptación. Windows no prepara servidores propios ni gestiona
dominios, runtimes o MCP; no controla XAMPP/Laragon. Los adaptadores de bases de datos
requieren sus propias conexiones y aceptación por motor.
Los respaldos PostgreSQL necesitan herramientas compatibles; descubrirlas desde
componentes privados en un equipo limpio sigue pendiente de aceptación.
[Requisitos de respaldos](POSTGRES_BACKUPS.md).

Se observaron sondas lentas y arranque de WebView intermitente en intentos del runner
Windows. El EXE original pasó después la aceptación con interfaz real y cierre
normal sin depuración; no se ha establecido la causa ni se certifica Windows 11.
[Estado y trabajo restante](STATUS_2026-12-11.md).

## Construcción para contribuidores

Consulta [DEVELOPMENT](DEVELOPMENT.md) y [RELEASING](RELEASING.md).
`npm run stack:build` verifica las fuentes y construye el stack en `.kubo-build`;
los resultados no se añaden a Git. Los workflows nativos producen los instaladores
y verifican sus ejecutables. Esto corresponde al desarrollo: el usuario del
instalador terminado no construye servidores ni necesita una terminal.
