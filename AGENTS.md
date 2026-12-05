# Kubo — instrucciones para agentes
Lee README.md y docs/PROJECT_CONTEXT.md, REQUIREMENTS.md, ARCHITECTURE.md, DESIGN_SYSTEM.md y ROADMAP.md antes de modificar código. Examina docs/mockups/stackdock.html y las imágenes originales. Kubo es el nombre actual; StackDock es el nombre histórico de los materiales. Conserva los originales y usa Kubo en código nuevo.

- Producto gratuito, open source, local-first, sin cuentas, sin Docker obligatorio y sin terminal para el usuario final. macOS y Linux primero.
- UI React/TypeScript; evaluar la propuesta previa Tauri 2/Rust como base. No convertir propuestas en decisiones definitivas sin registrar ADR y consultar cambios sustanciales.
- No ejecutar instalaciones del sistema, comandos privilegiados ni modificar hosts sin consentimiento explícito. No interpolar entradas en shell. Validar rutas, puertos y manifiestos; verificar integridad de descargas.
- Implementar por fases, con pruebas unitarias, integración y smoke tests por plataforma; no presentar datos simulados como reales.
- Mantener docs actualizados; reportar comandos ejecutados, resultados reales y limitaciones. No incluir secretos ni archivos de usuario en git.

Antes de entregar: sigue [CONTRIBUTING.md](CONTRIBUTING.md); todo cambio de código incluye pruebas de la misma área (`node scripts/check-pr-tests.mjs`). Trabaja en una rama `feat/` o `fixed/` con commits convencionales en inglés; interfaz y documentación en español.
