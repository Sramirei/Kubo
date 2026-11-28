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
