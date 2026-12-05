# Configuración del repositorio

Repositorio público: https://github.com/Sramirei/Kubo. Licencia MIT confirmada.
Mantenedor y CODEOWNER inicial: @Sramirei. No se invitó a otros colaboradores.

## Raíz e historial
El proyecto se consolidó en la raíz que contiene package.json. Tras el traslado
faltaban .git, .github y .gitignore; se reconstruyeron sin borrar los archivos
actuales. Se conservó el historial remoto (commit inicial e3ca2c9) y se subió el
bootstrap autorizado. No hubo force-push ni sustitución del historial remoto.
Los commits de bootstrap se integraron antes de activar la regla estricta. La
excepción permanente del propietario se documenta abajo, separada del bootstrap.

## Política de main
La política versionada en `.github/branch-protection.json` mantiene para los
colaboradores sin administración:
- Un PR y una aprobación humana de CODEOWNER.
- Aprobaciones obsoletas descartadas; último push aprobado por otra persona.
- Checks obligatorios y actualizados: pr-rules, web-checks, native-macos-arm64,
  native-macos-intel y native-linux-x64.
- Conversaciones resueltas e historial lineal.
- Sin force-push ni eliminación de main.

CODEOWNERS por sí solo no impone aprobación: la protección remota hace cumplir
la regla. Para inspeccionar el estado efectivo con permisos de administración:

```sh
gh api repos/Sramirei/Kubo/branches/main/protection
```

El archivo versionado no se aplica solo. Tras añadir el check `pr-rules`, un
administrador debe actualizar la protección y crear la etiqueta de excepción:

```sh
gh api -X PUT repos/Sramirei/Kubo/branches/main/protection --input .github/branch-protection.json
gh label create sin-pruebas --repo Sramirei/Kubo --description "Excepción de pruebas aprobada por un mantenedor"
```

El 28 de noviembre de 2026 el propietario solicitó poder integrar sus cambios sin
PR ni autorización de terceros. Se configuró `enforce_admins: false`. Actualmente
@Sramirei es el único administrador: puede hacer push directo a `main` o integrar
sus PR sin aprobación ajena. La excepción es por rol, por lo que futuros
administradores también podrán usarla. Mantener al equipo con escritura cuando
no necesite administración; añadir CODEOWNERS no concede este bypass.

La CI sigue ejecutándose con cada push a `main`, aunque el administrador puede
integrar sin esperar sus resultados. Los colaboradores sin administración siguen
necesitando PR, aprobación de CODEOWNER y los checks obligatorios. Para incorporar
revisores después, ver GOVERNANCE.md.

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
- Cinco instaladores y SHA256SUMS están publicados en v0.1.0-alpha.1 (prerelease).
- Digests y referencia del borrador: docs/evidence/release-v0.1.0-alpha.1.json.
- Publicación solicitada por el propietario y realizada el 28 de noviembre de 2026.
- Descarga pública: https://github.com/Sramirei/Kubo/releases/tag/v0.1.0-alpha.1.

La documentación posterior puede avanzar respecto al commit del release. No
reutilizar una versión para publicar binarios de otro commit.

## Referencias
- https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-protected-branches/about-protected-branches
- https://docs.github.com/en/actions/reference/runners/github-hosted-runners
- https://v2.tauri.app/distribute/pipelines/github/
