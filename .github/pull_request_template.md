<!-- Título en Conventional Commits: feat: …, fix: …, docs: … -->
## Problema y cambio

Describe el comportamiento antes y después, y enlaza el issue.

## Pruebas (obligatorias)

Qué pruebas agregaste o cambiaste y qué comportamiento cubren:

- [ ] El cambio de código incluye pruebas de la misma área (`src/`, `src-tauri/`, `scripts/`).
- [ ] La corrección de un error incluye una prueba que fallaba antes.
- [ ] `npm test`, `npm run lint` y `npm run build` pasan.
- [ ] Si toca Rust: `cargo fmt --check`, `cargo test` y `cargo clippy -- -D warnings` pasan.
- [ ] Si toca la interfaz: `npm run test:e2e` pasa y adjunto capturas.

Salida resumida de los comandos y plataformas probadas de verdad:

```
```

Excepción (solo si algo no puede probarse): explica por qué. Un mantenedor decide
si aplica la etiqueta `sin-pruebas`.

## Entrega
- [ ] Documentación actualizada.
- [ ] Sin secretos, datos privados ni archivos de instalaciones externas.

## Riesgos y limitaciones

Este PR requiere aprobación de @Sramirei (o un CODEOWNER autorizado) y CI en verde.
