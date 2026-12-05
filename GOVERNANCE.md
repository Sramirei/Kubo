# Gobernanza y mantenimiento

Kubo recibe contribuciones públicas mediante issues y pull requests. La dirección
del producto y la aceptación de cambios corresponden al mantenedor y al equipo
de revisión que este designe. Mantenedor inicial: [@Sramirei](https://github.com/Sramirei).

## Reglas de integración
Estas reglas son obligatorias para colaboradores sin administración. La excepción
del propietario se describe más abajo.

- Rama principal: `main`. Trabajo mediante ramas y PR.
- Al menos una aprobación de CODEOWNER con permisos de escritura.
- Aprobaciones obsoletas descartadas cuando cambia el código.
- El último push requiere aprobación de alguien distinto de quien lo hizo.
- Pruebas obligatorias con cada cambio de código ([reglas](CONTRIBUTING.md#reglas-para-integrar-un-pr)).
- CI obligatoria: `pr-rules`, `web-checks`, `native-macos-arm64`, `native-macos-intel`, `native-linux-x64`.
- Conversaciones resueltas y rama actualizada antes del merge.
- Sin force-push ni eliminación de `main`.
- Los bots no aprueban PR. Un pipeline verde no sustituye la revisión humana.

La configuración efectiva de GitHub debe consultarse en Settings → Branches;
`CODEOWNERS` solo solicita revisores, no impone por sí mismo el bloqueo. El estado
aplicado se registra en [configuración del repositorio](docs/REPOSITORY_SETUP.md).

## Añadir equipo
En este repositorio personal no existen equipos de organización de GitHub.
El titular invita colaboradores con permisos de escritura y, una vez acepten,
los agrega a `.github/CODEOWNERS` mediante PR. Ejemplo de formato:
`* @Sramirei @usuario-del-equipo`. Cualquiera de esos propietarios puede satisfacer
la aprobación requerida. Dos nombres no significan dos aprobaciones obligatorias.
No otorgues administración cuando escritura sea suficiente.

Si Kubo pasa a una organización, puede sustituirse la lista por un equipo visible
con permisos de escritura, como `@organizacion/mantenedores`. Ninguna invitación ni
creación de equipo se realiza automáticamente a partir de este documento.

## Cambios del propietario
Por decisión del propietario, los administradores pueden hacer push directo a
`main` e integrar PR sin aprobación de otra persona. Actualmente @Sramirei es el
único administrador. GitHub no permite aprobar un PR propio; esta excepción
permite integrarlo sin esa aprobación mediante el bypass de administración.

La configuración usa `enforce_admins: false`: la excepción también alcanzaría a
cualquier futuro administrador. Los colaboradores con escritura siguen sujetos
a PR, aprobación de CODEOWNER y CI. Añadir un CODEOWNER no le da administración.
La CI sigue ejecutándose en los pushes a `main`, aunque no bloquea al administrador.
Se recomienda verificar los checks antes de integrar; la excepción no sustituye
las pruebas ni autoriza publicar automáticamente los releases.

## Releases
El workflow prepara los instaladores y checksums. Lanzado a mano deja un
borrador; un mantenedor publica expresamente, ya sea subiendo el tag de versión o
marcando `publish` ([flujo](docs/RELEASING.md)). La versión alpha
es una fundación de diagnóstico, no un sustituto funcional completo de XAMPP.
No se publican instaladores sin aclarar estado de firma y plataformas verificadas.

## Decisiones y conducta
Usa issues para propuestas y ADR para decisiones de arquitectura. Explica los
rechazos con razones técnicas o de alcance; conversa con respeto. El titular
puede designar mantenedores adicionales. Reportes de abuso y seguridad se
gestionan según CODE_OF_CONDUCT.md y SECURITY.md.
