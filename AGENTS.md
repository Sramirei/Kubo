# Kubo — instrucciones para agentes
Lee README.md y docs/PROJECT_CONTEXT.md, REQUIREMENTS.md, ARCHITECTURE.md, DESIGN_SYSTEM.md y ROADMAP.md antes de modificar código. Examina docs/mockups/stackdock.html y las imágenes originales. Kubo es el nombre actual; StackDock es el nombre histórico de los materiales. Conserva los originales y usa Kubo en código nuevo.

- Producto gratuito, open source, local-first, sin cuentas, sin Docker obligatorio y sin terminal para el usuario final. macOS y Linux primero.
- UI React/TypeScript; evaluar la propuesta previa Tauri 2/Rust como base. No convertir propuestas en decisiones definitivas sin registrar ADR y consultar cambios sustanciales.
- No ejecutar instalaciones del sistema, comandos privilegiados ni modificar hosts sin consentimiento explícito. No interpolar entradas en shell. Validar rutas, puertos y manifiestos; verificar integridad de descargas.
- Implementar por fases, con pruebas unitarias, integración y smoke tests por plataforma; no presentar datos simulados como reales.
- Mantener docs actualizados; reportar comandos ejecutados, resultados reales y limitaciones. No incluir secretos ni archivos de usuario en git.

Primera tarea: revisar referencias, documentar ADR inicial y plan; crear scaffold solo después de identificar dependencias y riesgos. Priorizar una vertical de detección y estado de servicios antes de instalación real.
