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
  en Linux; windows-native para el Administrador de credenciales de Windows.
  Backends explícitos, sin fallback de producción en memoria. No se usa
  el kernel keyring efímero como sustituto del almacén persistente. Ver ADR 0006.
- Se necesita un servicio de secretos desbloqueado en el escritorio Linux, como
  GNOME Keyring. No se instala en el equipo del usuario ni se guarda texto plano
  cuando falta. CI prepara un servicio aislado para probar la integración.

## Preview Windows

- `windows-sys =0.61.2` (MIT/Apache-2.0), dependencia exclusiva de Windows para
  APIs Win32 de procesos, Job Objects y canales heredados explícitamente. Ya era
  transitiva; declararla permite usar las APIs sin modificar macOS/Linux.
- NSIS y el bootstrapper WebView2 se gestionan mediante el bundler existente de
  Tauri en el runner Windows. No se añaden librerías frontend ni instaladores al Mac.
- El lockfile conserva las versiones anteriores y añade únicamente dependencias
  de la nueva selección `keyring/windows-native` y la dependencia Win32 directa.

## Adaptadores locales por motor
- rusqlite 0.43.0, MIT; `bundled` incorpora SQLite (dominio público), sin servidor
  ni biblioteca del SO adicional. Se activan backup, hooks, limits y caché de sentencias.
- mysql_async 0.37.1, MIT/Apache-2.0; protocolo MySQL/MariaDB asíncrono. La opción
  minimal-rust evita depender de zlib del sistema. Se limita a loopback en esta entrega.
- mongodb 3.10.2, Apache-2.0; driver oficial, BSON y TLS de sus dependencias. Se
  activa redact-errors y la configuración del adaptador conserva conexiones locales.
Versiones exactas y transitivas se conservan en Cargo.lock. Los tres son drivers
embebidos en la app; no instalan ni redistribuyen servidores MySQL/MongoDB del usuario.

## MCP M1

Se incorpora `rmcp =3.12.0`, SDK Rust oficial MCP (Apache-2.0, MSRV 1.88),
solo servidor/stdio, para protocolo y compatibilidad; sin HTTP ni API de modelos.
`getrandom =0.4.3` (MIT/Apache-2.0) genera tokens/IDs con el CSPRNG del SO;
`subtle =2.6.1` (BSD-3-Clause) compara secretos en tiempo constante.
Versiones verificadas en metadatos crates.io, compatibles con Rust 1.100.1.
El almacén seguro usa keyring existente con servicio MCP separado.
No instalan software del sistema ni incluyen credenciales de agentes.

## Instalador B2 — 2026-12-04

Rust: sha2 0.10.9 (integridad SHA256), flate2 1.1.11 (gzip), tar 0.4.46
(extracción con controles propios) y reqwest 0.13.5/rustls (HTTPS incremental y
cancelación). Son necesarias para evitar shells/instaladores externos y verificar
antes de ejecutar. Versiones exactas en Cargo.toml y transitivas en Cargo.lock.

Paquete web construido con fuentes verificadas: Apache 2.4.71, PHP 8.4.28,
APR 1.7.6, APR-util 1.6.6, PCRE2 10.49, OpenSSL 3.5.10. Procedencias y hashes en
scripts/stack-sources.json; avisos en payload/licenses. El archivo compilado y
catalog.generated.json son artefactos locales ignorados; beforeBuildCommand los
construye/verifica antes de empaquetar. No se instala un compilador al usuario.

MySQL Community 8.4.13.1 (servidor informa 8.4.13): distribución Oracle, GPL-2.0
con excepciones y avisos incluidos. PostgreSQL 18.7: distribución Theseus con
licencias y dependencias incluidas; las licencias Apache/MIT del empaquetador no
sustituyen las de PostgreSQL y sus bibliotecas. Catálogo compilado con URL, bytes
y SHA256 en src-tauri/installer-catalog.json. La confianza de descarga se basa en
HTTPS + hash fijado en el ejecutable, no en una firma remota verificada en runtime.
La distribución pública exige revisar avisos/fuentes correspondientes y firmar
el paquete de Kubo; el build local ad hoc no prueba notarización.
