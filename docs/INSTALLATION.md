# Instalar Kubo

Kubo está en fase alpha: esta versión diagnostica herramientas y puertos. Todavía
no instala ni inicia servicios. No necesita cuenta, terminal ni Docker para usar
un paquete que ya esté instalado. Los comandos siguientes son alternativas para
verificar descargas o instalar desde gestores del SO.

## Estado de la primera alpha

[v0.1.0-alpha.1](https://github.com/Sramirei/Kubo/releases/tag/v0.1.0-alpha.1)
está publicada como versión preliminar con DMG ARM64/Intel, DEB, RPM y AppImage.
Ver [evidencia y hashes](evidence/release-v0.1.0-alpha.1.json).

## Descargar
Revisa [Releases](https://github.com/Sramirei/Kubo/releases) y elige tu plataforma.
Un release en borrador sólo es visible para mantenedores; no significa que ya
haya una descarga pública. Usa únicamente los archivos adjuntos del release
publicado y compara su versión con las notas. No descargues el ZIP de código
fuente esperando un instalador.

| Equipo | Archivo |
|---|---|
| macOS Apple Silicon (M1 o posterior) | `.dmg` con `aarch64` |
| macOS Intel | `.dmg` con `x64` |
| Ubuntu/Debian x86_64 | `.deb` con `amd64` |
| Fedora/RHEL compatibles x86_64 | `.rpm` con `x86_64` |
| Otras distribuciones x86_64 compatibles | `.AppImage` con `amd64`/`x86_64` |

## macOS
Abre el DMG y arrastra Kubo a Aplicaciones. Abre Kubo desde Aplicaciones.
El objetivo de empaquetado es macOS 13 o posterior, con builds separados para
Apple Silicon e Intel. Los mínimos no equivalen a todos los sistemas probados.

Las alphas iniciales pueden estar sin firma de Developer ID y sin notarización;
macOS puede bloquear su apertura. Revisa las notas del release. No desactives
Gatekeeper ni elimines atributos de seguridad como paso automático. Si no puedes
abrir la alpha con la política de tu equipo, compila desde código fuente o espera
una distribución firmada. La firma/notarización requiere credenciales y política
de distribución que no están configuradas en esta etapa.

## Linux
DEB/RPM: abre el archivo con el gestor gráfico de paquetes y revisa las
dependencias. La instalación del paquete del sistema puede pedir autenticación.
Kubo no necesita ejecutarse como root después de instalarse.

AppImage: desde Propiedades → Permisos habilita ejecutar como programa y abre
el archivo. La etiqueta exacta depende de tu escritorio. Puede necesitar FUSE.
La base inicial de compilación es Ubuntu 22.04 con WebKitGTK 4.1; AppImage no
garantiza compatibilidad con todas las distribuciones ni con glibc más antigua.
No hay paquetes ARM64 Linux en esta primera matriz.

Alternativas de terminal, ajustando el nombre al archivo descargado:

```sh
sudo apt install ./Kubo_VERSION_amd64.deb
sudo dnf install ./Kubo-VERSION.x86_64.rpm
chmod +x ./Kubo_VERSION_amd64.AppImage
./Kubo_VERSION_amd64.AppImage
```

Estos son ejemplos de uso del gestor de tu SO, no comandos que Kubo ejecuta.

## Integridad
Descarga también `SHA256SUMS.txt` del mismo release. La verificación de todos los
paquetes requiere haberlos descargado; para uno solo compara su hash con la línea
correspondiente del archivo. macOS: `shasum -a 256 archivo.dmg`.
Linux: `sha256sum archivo.AppImage`. No abras un archivo si el hash difiere.

## Primera apertura
Kubo muestra las herramientas que encuentra, rutas y puertos conocidos.
«No encontrado» sólo se refiere a las rutas revisadas. «Puerto abierto» no
identifica al programa que lo utiliza. La alpha ejecuta únicamente sondas fijas de versión/readiness con timeout, sin
arrancar/detener servicios ni requerir credenciales de bases de datos. Las funciones futuras muestran su fase prevista.

## Desinstalar
macOS: cierra Kubo y mueve la app a Papelera. Linux: usa el gestor de paquetes
para DEB/RPM, o elimina el AppImage después de cerrarlo. Esta alpha no crea
servicios del sistema ni preferencias persistentes. No borres instalaciones o
datos de otras herramientas como parte de desinstalar Kubo.

## Desde código fuente
Ver [desarrollo](DEVELOPMENT.md). Para crear instaladores del SO actual:
`CI=true npm run tauri -- build --ci` (evita la decoración de Finder al crear DMG). No necesitas contratar servicios externos para
compilar. El estado efectivo de pruebas está en [VALIDATION.md](VALIDATION.md).
