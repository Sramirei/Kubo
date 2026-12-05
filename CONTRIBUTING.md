# Contribuir a Kubo

Los PR de la comunidad son bienvenidos. Esta guía va desde descargar el proyecto
hasta que tu cambio entra en `main`. La visión y los límites están en el
[README](README.md), los [requisitos](docs/REQUIREMENTS.md) y el
[roadmap](docs/ROADMAP.md).

## 1. Acordar el cambio

- Error: abre un issue con pasos, versión, sistema y arquitectura.
- Función grande o cambio de arquitectura: acuerda el alcance en un issue y
  registra un ADR en `docs/adr/` antes de programar.
- Un PR resuelve una cosa. Evita refactors masivos junto a una corrección.

## 2. Preparar el equipo

Node 22.12+, Rust 1.100.1 (con `rustfmt` y `clippy`), git y las
[dependencias de Tauri](https://v2.tauri.app/start/prerequisites/). Detalles en
[desarrollo](docs/DEVELOPMENT.md).

## 3. Descargar el proyecto

Sin permiso de escritura, haz **fork** en GitHub y clona tu copia:

```sh
git clone https://github.com/TU_USUARIO/Kubo.git
cd Kubo
git remote add upstream https://github.com/Sramirei/Kubo.git
npm ci
npm run desktop
```

Con permiso de escritura, clona directamente `Sramirei/Kubo`.

## 4. Crear una rama

Siempre desde `main` actualizado:

```sh
git switch main
git pull upstream main          # `origin` si clonaste el repositorio principal
git switch -c feat/exportar-vistas
```

| Prefijo | Uso |
|---|---|
| `feat/` | Función nueva |
| `fixed/` | Corrección |
| `docs/` | Solo documentación |

## 5. Programar con pruebas

**Todo cambio de código incluye pruebas.** Una corrección incluye una prueba que
fallaba antes del arreglo.

| Cambias | Prueba que se espera |
|---|---|
| `src/**` (interfaz) | `*.test.tsx` junto al componente, o un caso en `tests/` |
| `src-tauri/src/**` (Rust) | `#[test]` en el módulo o en su `tests.rs` |
| `scripts/*.mjs` | Un caso en `scripts/tests/` |
| Solo documentación o configuración | No se exige |

Las pruebas que necesitan un motor real van marcadas `#[ignore]` y usan instancias
desechables (`scripts/test-postgres.mjs`, `test-mysql.mjs`, `test-mongo.mjs`).
**Nunca** las ejecutes contra tus bases personales. No presentes datos simulados
como evidencia de un adaptador real.

## 6. Comprobar antes de enviar

```sh
npm test
npm run lint
node --test scripts/tests/*.test.mjs
npm run build
npm run test:e2e                 # obligatorio si cambia la interfaz
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo test --locked --manifest-path src-tauri/Cargo.toml
cargo clippy --locked --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
node scripts/check-pr-tests.mjs  # compara tu rama con origin/main
```

## 7. Commit y push

Mensajes en inglés con [Conventional Commits](https://www.conventionalcommits.org/es/):
`feat:`, `fix:`, `docs:`, `test:`, `refactor:`, `perf:`, `build:`, `ci:`, `chore:`.

```sh
git add -p
git commit -m "feat: export views to SQL"
git push -u origin feat/exportar-vistas
```

## 8. Enviar el pull request a revisión

Abre el enlace que imprime `git push`, o con GitHub CLI:

```sh
gh pr create --base main --fill
```

Completa la plantilla: problema, cambio, pruebas con su resultado, plataformas
probadas de verdad y riesgos. Usa **draft** para pedir comentarios sobre trabajo
parcial.

## Reglas para integrar un PR

| Regla | Cómo se comprueba |
|---|---|
| El código lleva pruebas de la misma área | Check automático `pr-rules` |
| Ninguna prueba queda con `.only` | `pr-rules` |
| Título en Conventional Commits | `pr-rules` |
| Tests, lint, build, e2e y Rust en macOS y Linux | Checks `web-checks` y `native-*` |
| Aprobación de un propietario de código | Revisión en GitHub |
| Conversaciones resueltas y rama actualizada | Protección de `main` |
| Documentación al día y capturas si cambia la UI | Revisión |
| Sin secretos, `.env`, binarios ni datos reales | Revisión |

Si un cambio no admite pruebas (por ejemplo, un ajuste puramente visual de CSS
junto a un componente), explícalo en el PR. Solo un mantenedor puede aplicar la
etiqueta `sin-pruebas`.

## 9. Revisión y merge

Responde los comentarios con nuevos commits en la misma rama y vuelve a pedir
revisión; los cambios nuevos invalidan aprobaciones anteriores. Un mantenedor
integra con historial lineal (squash o rebase). Después:

```sh
git switch main && git pull upstream main
git branch -d feat/exportar-vistas
```

Las ejecuciones de CI de contribuidores externos pueden requerir aprobación de un
mantenedor. Nunca uses `pull_request_target` para ejecutar código de un fork.

El propietario @Sramirei, actualmente único administrador, puede hacer push directo
a `main` o integrar sus PR sin aprobación mediante la excepción de administración.
Esta excepción también se aplica a futuros administradores; los colaboradores con
escritura mantienen los requisitos anteriores. Ver [gobernanza](GOVERNANCE.md).

## Convenciones de código

- TypeScript estricto; React funcional; componentes y lógica por feature.
- Rust sin shell interpolado. IPC pequeño, tipado y con permisos mínimos.
- Validar rutas, puertos y manifiestos; verificar integridad de descargas.
- Nunca apropiar procesos externos ni instalar software del sistema o editar
  `hosts` sin consentimiento.
- Interfaz y documentación en español; sin dependencias de pago ni cuentas.
- Lockfiles incluidos; explica en el PR los cambios de dependencias.

## Licencia de las contribuciones

Se ofrecen bajo la licencia del repositorio. Conserva los avisos de dependencias y
confirma que puedes aportar cualquier recurso externo. No se exige CLA en esta
etapa. Marca y recursos: [marca](docs/BRANDING.md).
