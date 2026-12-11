# Preparar y publicar una versión

## Flujo
1. Acordar alcance; actualizar CHANGELOG, la versión y `docs/releases/<versión>.md`.
2. Hacer coincidir package.json, package-lock.json, Cargo.toml, Cargo.lock y tauri.conf.json.
3. Integrar en `main` y comprobar CI.
4. Publicar de una de estas dos formas:
   - **Tag**: `git tag vX.Y.Z-alpha.N && git push origin vX.Y.Z-alpha.N` publica la
     prerelease si todo pasa.
   - **Manual**: Actions → Prepare installers → Run workflow sobre `main`. Sin
     marcar `publish` deja un borrador para revisar.
   - **Candidata en rama**: ejecutar el mismo workflow sobre `feat/…` o `fixed/…`
     construye y acepta los instaladores, pero no crea release ni reserva un tag.
     Los paquetes quedan en los artefactos del workflow para revisión.
5. El workflow repite la CI y construye el DMG (macOS ARM64), el DEB (Linux x64,
   con instalación limpia en Ubuntu 22.04 y 24.04) y el EXE (Windows x64, con
   instalación y desinstalación en Windows Server 2022).
6. `verify-release.mjs` exige exactamente esos tres instaladores, sus SHA256, la
   versión y que el de Windows venga del mismo commit. Adjunta además
   `SHA256SUMS.txt`, `BUILD.json` y `BUILD-windows.json`.
7. Al publicar, `publish-packages.mjs` verifica los tres instaladores y metadatos,
   publica el artefacto OCI `ghcr.io/sramirei/kubo-installers:<versión>` asociado al
   repositorio y lo descarga por digest. Compara todos los archivos, adjunta
   `PACKAGES.json` y solo entonces hace pública la prerelease.
8. En la primera publicación, comprobar en GitHub Packages que la visibilidad del
   paquete sea pública y verificar una descarga anónima. GitHub crea paquetes nuevos
   privados por defecto; la asociación al repositorio no cambia su visibilidad.
9. Probar la instalación en equipos reales y revisar notas y limitaciones.

Un fallo deja la versión sin publicar. Reejecutar puede actualizar un borrador de
la misma versión; una release publicada no se modifica. No reutilices una versión
para otro commit.

## Recuperar solo la publicación

Si los nueve jobs de compilación/aceptación pasaron y solo falló `draft`, usa
**Publish accepted installers** desde `main`, con el ID de **Prepare installers**
y el SHA completo de sus binarios. No crea instaladores nuevos ni mueve el tag:
valida los checks originales, la ascendencia en `main`, el borrador, la versión,
los hashes y ambos `BUILD`. Descarga los mismos adjuntos, verifica Packages y
publica el borrador. Rechaza releases públicas y commits distintos.

`RECOVERY.json` distingue el commit de los binarios del commit y ejecución que
recuperaron la publicación. Se conserva `BUILD.json` sin cambiar su procedencia.
ORAS se fija a 1.3.1, incluido en el catálogo y checksums de la acción fijada;
que exista una versión más reciente no implica que esa acción la soporte.

Las fuentes fijadas de Apache se obtienen del archivo oficial cuando salen del
espejo temporal. El cambio de URL de httpd 2.4.71 conserva el SHA-256 comprobado
`6b0433674ded858d2ac01e95345935ce127d5d287471762f0a7f10f4969cbfe8`.

## Reproducibilidad y permisos
Lockfiles incluidos, toolchain Rust 1.100.1 y Node 22. GitHub Actions usa runners
estándar de repositorio público. Los jobs de compilación tienen lectura; sólo el
job que adjunta el borrador tiene `contents:write` y `packages:write`. La publicación
usa el token efímero de Actions; no se agrega un token personal al repositorio.
Ningún PR de fork tiene secretos.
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
