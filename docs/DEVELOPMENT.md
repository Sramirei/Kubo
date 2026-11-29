# Desarrollo

## Requisitos
- Node 22.12+ (probado 22.23.2), npm y Rust/Cargo 1.100.1.
- macOS: Xcode y Command Line Tools. Objetivo de paquete macOS 13+.
- Linux: WebKitGTK 4.1 y dependencias de Tauri. CI usa Ubuntu 22.04 x86_64.

Consulta la [lista oficial de Tauri](https://v2.tauri.app/start/prerequisites/).
Instala requisitos de sistema sólo con consentimiento de quien administra el equipo.
Rust puede instalarse con rustup; el launcher de Kubo encuentra `CARGO_HOME/bin`
o `~/.cargo/bin` sin editar los perfiles de shell.

```sh
git clone https://github.com/Sramirei/Kubo.git
cd Kubo
npm ci
npm run desktop
```

No hay variables secretas, servidores remotos ni Docker necesarios. Para desarrollo
web: `npm run dev`, http://127.0.0.1:1420. El diagnóstico necesita Tauri; la vista
web no inventa resultados. `npm run desktop:build -- --debug --ci` compila el
ejecutable con recursos incluidos. No es necesario arrancar Vite para usar ese build.

## Comandos
| Comando | Uso |
|---|---|
| `npm test` | Pruebas frontend |
| `npm run lint` | ESLint, sin warnings |
| `npm run build` | TypeScript y bundle web |
| `npm run test:native` | Rust; requiere Cargo en PATH de la sesión |
| `npm run test:e2e` | Smoke web con Chromium de Playwright |
| `KUBO_CHROME_CHANNEL=chrome npm run test:e2e` | Usar Chrome instalado |
| `npm run brand:generate` | Regenerar derivados de las imágenes originales |
| `npm run tauri -- info` | Diagnóstico del entorno de compilación |
| `CI=true npm run tauri -- build --ci` | Paquetes del SO actual, sin automatizar Finder |

Para Rust sin PATH de shell: `~/.cargo/bin/cargo test --locked --manifest-path src-tauri/Cargo.toml`.
Antes de un PR: `cargo fmt --manifest-path src-tauri/Cargo.toml --check` y
`cargo clippy --locked --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings`.

## Pruebas nativas
Linux CI usa tauri-driver, WebKitWebDriver y Xvfb para abrir el WebView real y
comprobar diagnóstico IPC, búsqueda, marca y controles de solo lectura.
El script activa TAURI_WEBVIEW_AUTOMATION=true únicamente para el driver y sus
procesos de prueba; el entorno normal de la app no lo habilita.
`xvfb-run -a node scripts/native-smoke.mjs` necesita esos drivers y un build debug.
macOS tiene smoke manual por UI; el driver directo de Tauri no dispone de
WKWebView driver. No se añade una API de automatización al build de distribución.

## Límites de datos
Las fixtures sólo existen en pruebas. Nunca añadas un proveedor simulado como
fallback silencioso del IPC. Limpia los resultados si falla una actualización;
evita presentar una captura anterior como estado actual del equipo.

## Diagnóstico real para contribuir
El ejecutable acepta `--diagnostics` y emite el mismo informe JSON del núcleo sin
abrir una ventana: `src-tauri/target/debug/kubo --diagnostics` después de compilar.
Puede contener rutas de tu equipo: no subas el informe completo a Git ni a issues
sin revisarlo y ocultar información personal. No hay telemetría automática.
La raíz actual tiene package.json; ya no existe la subcarpeta Kubo/Kubo.

## Espacio en disco
Los perfiles Rust de desarrollo y pruebas usan `debug = 0` e
`incremental = false` para reducir artefactos. La carpeta `src-tauri/target` es
regenerable: acumula ejecutables, dependencias compiladas y metadatos; no contiene
código fuente. Si cambia el toolchain o crece durante el desarrollo, cierra Kubo si se está
ejecutando desde target, detén `npm run desktop` y ejecuta `npm run clean:build`. El siguiente build recompila.

La limpieza se limita al target de este checkout. Conserva `dist-release`, los
originales de marca, código y las cachés compartidas de Rust/npm. No elimines
carpetas de otros proyectos ni archivos personales para liberar espacio de Kubo.

## Integración PostgreSQL aislada
`npm run test:database` requiere binarios PostgreSQL ya instalados. En macOS
busca `/Library/PostgreSQL/18/bin`; en Linux puede indicarse
`KUBO_PG_BIN=/ruta/a/bin npm run test:database`. Crea un cluster temporal propio,
puerto libre loopback y datos exclusivamente de prueba; lo detiene y elimina al
terminar. Nunca usa el servidor personal del puerto 5432 ni sus credenciales.
`node scripts/test-postgres.mjs --ui` mantiene una fixture para QA manual hasta
Ctrl+C; imprime sus parámetros de conexión. No es una conexión de demostración
incluida en la aplicación.
