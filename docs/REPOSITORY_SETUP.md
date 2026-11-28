# Configuración del repositorio

Repositorio público: https://github.com/Sramirei/Kubo. Licencia MIT confirmada.
Mantenedor y CODEOWNER inicial: @Sramirei. No se invitó a otros colaboradores.

## Raíz e historial
El proyecto se consolidó en la raíz que contiene package.json. Tras el traslado
faltaban .git, .github y .gitignore; se reconstruyeron sin borrar los archivos
actuales. Se conservó el historial remoto (commit inicial e3ca2c9) y se subió el
bootstrap autorizado. No hubo force-push ni sustitución del historial remoto.
Los commits de bootstrap se integraron antes de activar la regla estricta. Una
vez cerrada esta carga inicial no hay excepción de bootstrap para cambios futuros.

## Política de main
La política versionada en `.github/branch-protection.json` se aplica al cerrar el
bootstrap, después de verificar CI y los instaladores:
- Un PR y una aprobación humana de CODEOWNER.
- Aprobaciones obsoletas descartadas; último push aprobado por otra persona.
- Checks obligatorios y actualizados: web-checks, native-macos-arm64,
  native-macos-intel y native-linux-x64.
- Conversaciones resueltas, historial lineal y reglas aplicables a administradores.
- Sin force-push ni eliminación de main.

CODEOWNERS por sí solo no impone aprobación: la protección remota hace cumplir
la regla. Para inspeccionar el estado efectivo con permisos de administración:

```sh
gh api repos/Sramirei/Kubo/branches/main/protection
```

GitHub no permite aprobar un PR propio. Con un único CODEOWNER, los PR del propio
mantenedor necesitarán otro revisor autorizado; no se desactiva la regla para
resolverlo. Las contribuciones externas pueden ser revisadas por @Sramirei.
Para incorporar equipo después, ver GOVERNANCE.md.

## Ajustes adicionales verificados
- main por defecto; sólo squash merge, sin merge commit/rebase/auto-merge.
- Eliminación de ramas integradas y actualización de ramas habilitadas.
- Actions: permisos de lectura por defecto, sin aprobar PR desde workflows.
- Aprobación de workflows de todos los contribuidores externos.
- Reporte privado de vulnerabilidades habilitado; no se creó correo ficticio.
- CI de PR sin secretos ni pull_request_target; sólo el job de borrador tiene
  contents:write en el flujo de distribución.

## Evidencia de ejecución
- CI completa: https://github.com/Sramirei/Kubo/actions/runs/46185138130
- Preparación de instaladores: https://github.com/Sramirei/Kubo/actions/runs/46185138948
- Ambos runs finalizaron correctamente para el código b541bcf.
- Cinco instaladores y SHA256SUMS están en el borrador v0.1.0-alpha.1.
- Digests y referencia del borrador: docs/evidence/release-v0.1.0-alpha.1.json.
- Publicación del borrador: decisión manual del mantenedor tras revisar las notas.

La documentación posterior puede avanzar respecto al commit del release. No
reutilizar una versión para publicar binarios de otro commit.

## Referencias
- https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-protected-branches/about-protected-branches
- https://docs.github.com/en/actions/reference/runners/github-hosted-runners
- https://v2.tauri.app/distribute/pipelines/github/
