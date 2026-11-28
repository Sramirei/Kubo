# Estado actual de la configuración

El usuario confirmó MIT y @Sramirei como único CODEOWNER inicial el 2026-11-28.
Después de reubicar archivos faltaban .git, .github y .gitignore en la raíz. Se
reconstruyeron sin alterar los archivos de usuario; el historial remoto main se
conservó como base. La carga inicial autorizada se subió a main como 8ab1746, conservando el commit
remoto original. CI está en curso; protección estricta se aplicará al cerrar
bootstrap y verificar los checks, sin habilitar bypass posteriormente.
El registro histórico de preparación queda a continuación; el estado aplicado se
actualiza tras consultar GitHub.

---

# Configuración del repositorio

Repositorio: https://github.com/Sramirei/Kubo (público). El acceso inicial tenía
administración y una única rama main con README. No había branch protection.
Único colaborador con administración encontrado al revisar: @Sramirei.

## Configuración a aplicar y verificar
- Integrar la carga inicial preservando el historial remoto.
- main por defecto; squash merge, eliminación de ramas al integrar, sin auto-merge.
- Protección de main con revisión humana de CODEOWNER, último push revisado,
  aprobaciones obsoletas descartadas, checks obligatorios y conversaciones resueltas.
- Incluir administradores; impedir force-push y eliminación de main.
- Actions con permisos de lectura por defecto y sin aprobar PR desde workflows.
- Aprobación de workflows de todos los contribuidores externos antes de ejecutarlos.
- Reporte privado de vulnerabilidades si el API/plan lo permite.
- Borrador de release alpha con instaladores; publicación manual posterior.

Este documento describe la configuración deseada. El registro de estado efectivo
y sus evidencias se añadirá después de aplicar y consultar los cambios por API.
Los archivos `.github/` no configuran por sí solos la protección remota.

## Referencias
- https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-protected-branches/about-protected-branches
- https://docs.github.com/en/actions/reference/runners/github-hosted-runners
- https://v2.tauri.app/distribute/pipelines/github/

## Estado remoto verificado hasta ahora
- Descripción pública actualizada. main sigue siendo la rama por defecto.
- Squash habilitado; merge commit, rebase y auto-merge deshabilitados.
- Eliminación de ramas integradas y actualización de ramas habilitadas.
- API de Actions devuelve default_workflow_permissions=read y
  can_approve_pull_request_reviews=false.
- Política de forks: all_external_contributors. Reporte privado: enabled=true.
- main aún no protegida: la carga inicial y el arranque de CI están pendientes
  de confirmar titular/licencia antes de publicar código. No se declara que
  CODEOWNERS o la revisión obligatoria ya estén activos en GitHub.
- El único contenido remoto inicial es README.md. Los workflows y documentos
  nuevos están preparados localmente y aún no han corrido en GitHub.

La regla concreta revisable está en `.github/branch-protection.json`. Después de
la carga inicial verificada, una sesión administradora puede aplicarla con:

```sh
gh api --method PUT repos/Sramirei/Kubo/branches/main/protection --input .github/branch-protection.json
gh api repos/Sramirei/Kubo/branches/main/protection
```

No aplicar y luego desactivar la regla para subir el bootstrap: se carga primero
el proyecto autorizado y luego se activa una vez, sin excepciones de bypass.
