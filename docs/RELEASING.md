# Windows publicado y matriz conservada — 2026-12-05

El propietario solicitó dejar el instalador Windows descargable como los demás.
Se publicó [v0.2.0-alpha.2](https://github.com/Sramirei/Kubo/releases/tag/v0.2.0-alpha.2)
como prerelease exclusiva Windows, con EXE, SHA256, BUILD y aceptación nativa.
Se reconstruyó esa versión en Windows y se comprobó la descarga pública real.
La versión 0.2.0-alpha.1 y todos sus adjuntos DMG/DEB permanecieron idénticos.
El tag alpha.2 apunta al código de build; el registro documental posterior no lo mueve.

El pipeline de borrador DMG/DEB se conserva y no se usa para modificar la prerelease
Windows ya pública. Una próxima publicación conjunta debe usar otra versión,
ampliar expresamente su matriz aceptada y verificar sus tres plataformas.
[Evidencia de publicación](evidence/release-v0.2.0-alpha.2-windows.json).

# Matriz futura y preview Windows — 2026-12-05

Se conservan los workflows existentes para macOS y Linux. Windows se añade en
`.github/workflows/windows-installer.yml`, con permisos de lectura y artefactos
de prueba: no publica releases ni se incorpora al job `draft` actual.

El workflow Windows ejecuta los tests de scripts, fmt, tests Rust, clippy,
Credential Manager con una entrada temporal, build NSIS y diagnóstico del binario
real. Después instala en una ruta temporal con espacios/Unicode, abre/cierra la
ventana y desinstala comprobando que un marcador de datos se conserva. El runner
es desechable Windows Server 2022; aún se requiere aceptación en Windows 11.

`collect-installers.mjs` admite `KUBO_RELEASE_FORMATS=nsis`, conserva los formatos
anteriores y calcula el checksum del instalador. `verify-release.mjs` y el flujo
de publicación siguen exigiendo exactamente DMG ARM y DEB x64. Para una futura
release de las tres plataformas habrá que ampliar esa matriz y sus pruebas,
crear una versión nueva y aceptar Windows antes de publicar. No mezclar un
preview Windows de otro commit con los adjuntos públicos existentes.

Comandos de empaquetado para contribuidores, desde el SO correspondiente y con
sus dependencias ya preparadas:

| Plataforma | Configuración específica automática | Comando |
|---|---|---|
| macOS | `src-tauri/tauri.macos.conf.json` | `npm run tauri -- build --bundles app,dmg --ci` |
| Linux | `src-tauri/tauri.linux.conf.json` | `npm run tauri -- build --bundles deb --ci` |
| Windows | `src-tauri/tauri.windows.conf.json` | `npm run tauri -- build --bundles nsis --ci` |

Los workflows siguen siendo la fuente de la matriz aceptada: macOS ARM15+,
Ubuntu22.04/24.04 x64 y preview Windows x64. Compilar macOS Intel en CI no equivale
a publicar su instalador ni un stack Intel; tampoco habilita RPM/AppImage.

# Prerelease 0.2.0-alpha.1

El propietario pidió expresamente publicar instaladores para testers. El workflow
Prepare installers se ejecuta manualmente sobre un commit del repositorio y produce
solo un **borrador de prerelease** tras: CI general, instalación nativa y WebKit del
stack Linux, instalación del DEB en runners nuevos Ubuntu22.04/24.04 y aceptación
del ejecutable de release macOS ARM. No se publican Intel/Windows/RPM/AppImage.

Los dos instaladores se verifican por SHA256 y arquitectura/version exacta antes de
adjuntarlos. BUILD.json contiene commit/run. Un mantenedor verifica los archivos,
integra el código aprobado y publica el borrador; nunca se modifica una release ya
pública. La instrucción actual del propietario autoriza ese último paso una vez
pasen las comprobaciones. La versión anterior0.1.0-alpha.1 se conserva intacta.

Se excluyen de git binarios generados, caches, datos de usuario, CLAUDE.md e
.impeccable locales. Los bloques siguientes documentan el flujo histórico inicial.

# Preparar y publicar una versión

## Flujo
1. Acordar alcance, actualizar CHANGELOG, versión y notas en `docs/releases/` mediante PR o push del propietario.
2. Hacer coincidir package.json, package-lock.json, Cargo.toml, Cargo.lock y tauri.conf.json.
3. Integrar los cambios y comprobar CI. Los PR de colaboradores requieren aprobación
   de CODEOWNER; el propietario puede usar la excepción descrita en GOVERNANCE.md.
4. En Actions → Prepare installers → Run workflow, ejecutar sobre `main`.
5. El workflow repite CI y compila macOS ARM64, macOS Intel y Linux x64.
6. Adjunta DMG, DEB, RPM, AppImage y SHA256SUMS a un release **draft/prerelease**.
7. Descargar, verificar hashes y probar la instalación real en cada SO de destino.
8. Revisar licencias, notas, limitaciones y estado de firma. Un mantenedor publica
   el borrador expresamente desde GitHub cuando estas comprobaciones estén listas.

No se publica automáticamente al subir un tag. El workflow actual sólo admite
versiones `X.Y.Z-alpha.N` y sólo crea borrador cuando se ejecuta sobre main.
Un fallo deja el release sin publicar. Reejecutar puede actualizar adjuntos de un
borrador de la misma versión; no permite modificar una release ya pública.
No reutilices una versión para un commit diferente: crea una versión nueva.

## Reproducibilidad y permisos
Lockfiles incluidos, toolchain Rust 1.100.1 y Node 22. GitHub Actions usa runners
estándar de repositorio público. Los jobs de compilación tienen lectura; sólo el
job que adjunta el borrador tiene contents:write. Ningún PR de fork tiene secretos.
La CI del PR no ejecuta `pull_request_target`. Los artefactos intermedios se
conservan 14 días; los adjuntos del release siguen su política de GitHub Releases.

## Firma y compatibilidad
No se han configurado certificados, secretos de Apple ni claves de firma Linux.
Las primeras alphas deben indicar que los paquetes no están firmados/notarizados.
No añadir actualizador automático sin diseño de firma/verificación y recuperación.
DMG generado no equivale a instalación probada en todos los macOS; RPM/DEB
generados no equivalen a certificación de todas las distros.

Antes de una versión estable se necesitan políticas de soporte, pruebas de
instalación/desinstalación/actualización, accesibilidad y seguridad de los módulos
que escriban en el sistema. Ver roadmap y VALIDATION.md.
