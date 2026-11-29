# Dependencias y reproducibilidad

El `skills-lock.json` entregado en la carpeta padre contiene procedencias y hashes
de skills de agentes: no es un lockfile de la aplicación y no se ejecuta ni instala.
Se revisó completo; no obliga a usar Docker, Kubernetes, Terraform o React Native.

## Aplicación
- React/React DOM: UI declarativa, MIT.
- Tauri 2 y su API: WebView del sistema e IPC, MIT o Apache-2.0.
- Serde/serde_json: serialización del informe IPC y exportación diagnóstica, MIT o Apache-2.0.
- tokio-postgres: driver PostgreSQL, MIT o Apache-2.0; protocolo textual, parámetros y cancelación.
- Tokio (MIT) y futures-util (MIT o Apache-2.0): sesiones asíncronas y consumo incremental de resultados.
- libc: terminar grupos Unix de sondas con timeout; MIT o Apache-2.0. Ya era transitiva de Tauri.
- Lucide React: iconos lineales, ISC. Sus avisos permanecen en la dependencia.
- Sharp: generación reproducible de tamaños y formatos de marca, Apache-2.0, sólo desarrollo.
- Vite/TypeScript: compilación; ESLint: análisis; Vitest/Testing Library: comportamiento;
  Playwright: smoke de navegador. Son dependencias de desarrollo, no servicios pagos.

Versiones exactas npm en package.json/package-lock.json; grafo Rust en Cargo.lock.
Usar `npm ci` y `cargo ... --locked`. No actualizar automáticamente en una release.
Toolchain probado: Node 22.23.2 y Rust/Cargo 1.100.1, macOS ARM64. CI fija Rust 1.100.1 con MSRV declarado 1.100; incluye macOS ARM64/Intel y Linux x86_64.

No hay dependencias de cuentas, suscripciones, backend remoto ni contenedores.
La instalación inicial necesita Internet para descargar dependencias de desarrollo;
el diagnóstico de la app compilada sólo consulta el equipo local. Gratuito no
significa que firma/notarización, hardware de QA o infraestructura futura carezcan
de costes; se decidirán antes de la distribución.

MIT fue confirmada por el titular e incorporada en LICENSE. La revisión completa
de avisos transitivos y proveedores de futuros binarios se mantiene como requisito
de distribución; no se redistribuyen Node, XAMPP o PostgreSQL del usuario.

## Acciones y CSV
- tauri-plugin-dialog: selector nativo de guardado; MIT o Apache-2.0. Linux usa
  xdg-portal en vez de GTK directo para conservar la familia Tauri 2.13 existente.
  Su dependencia interna plugin-fs no implica permisos generales de filesystem JS.
- csv: validación de cabeceras/filas y vista previa antes de COPY; MIT o Unlicense.
- tempfile: publicar una exportación completa de forma atómica; MIT o Apache-2.0.
- bytes: bloques de COPY, MIT. Son bibliotecas libres, sin servicios externos.
Se conservan perfiles dev/test compactos y no se instalan paquetes del sistema
para trabajar en esta entrega.

## Credenciales seguras
- keyring 3.6.3 (MIT/Apache-2.0), dependencias por plataforma: apple-native para
  Keychain de macOS; async-secret-service, Tokio y crypto-rust para Secret Service
  en Linux. Backends explícitos, sin fallback de producción en memoria. No se usa
  el kernel keyring efímero como sustituto del almacén persistente. Ver ADR 0006.
- Se necesita un servicio de secretos desbloqueado en el escritorio Linux, como
  GNOME Keyring. No se instala en el equipo del usuario ni se guarda texto plano
  cuando falta. CI prepara un servicio aislado para probar la integración.
