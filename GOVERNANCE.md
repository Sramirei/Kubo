# Gobernanza y mantenimiento

Kubo recibe contribuciones públicas mediante issues y pull requests. La dirección
del producto y la aceptación de cambios corresponden al mantenedor y al equipo
de revisión que este designe. Mantenedor inicial: [@Sramirei](https://github.com/Sramirei).

## Reglas de integración
- Rama principal: `main`. Trabajo mediante ramas y PR.
- Al menos una aprobación de CODEOWNER con permisos de escritura.
- Aprobaciones obsoletas descartadas cuando cambia el código.
- El último push requiere aprobación de alguien distinto de quien lo hizo.
- CI obligatoria: `web-checks`, `native-macos-arm64`, `native-macos-intel`, `native-linux-x64`.
- Conversaciones resueltas y rama actualizada antes del merge.
- Sin force-push ni eliminación de `main`. Las reglas incluyen administradores.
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

## Cambios propios y emergencia
GitHub no permite aprobar un PR propio. Se necesita otro CODEOWNER autorizado;
no se debe desactivar la protección para resolver ese caso. La carga inicial de
un repositorio vacío de producto es una operación de bootstrap documentada antes
de activar las reglas; después de activarlas no hay excepción de bootstrap.

## Releases
Los workflows preparan borradores con instaladores y checksums. Un mantenedor
revisa evidencias y publica expresamente cuando corresponda. La versión alpha
es una fundación de diagnóstico, no un sustituto funcional completo de XAMPP.
No se publican instaladores sin aclarar estado de firma y plataformas verificadas.

## Decisiones y conducta
Usa issues para propuestas y ADR para decisiones de arquitectura. Explica los
rechazos con razones técnicas o de alcance; conversa con respeto. El titular
puede designar mantenedores adicionales. Reportes de abuso y seguridad se
gestionan según CODE_OF_CONDUCT.md y SECURITY.md.
