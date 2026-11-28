# ADR 0001 — Fundaciones de escritorio

Fecha: 2026-11-28. Estado: decisión de implementación inicial, revisable con evidencia.

## Contexto y decisiones confirmadas por el producto
Kubo será gratuito, open source, local-first, sin cuentas ni Docker obligatorio.
macOS y Linux son las primeras plataformas. React/TypeScript y la referencia
minimalista oscura ya están indicados en los materiales. Los originales son inmutables.

## Alternativas y decisión técnica
Se adopta la propuesta existente Tauri 2 + Rust + React/TypeScript para esta fase.
El núcleo tiene acceso al sistema mediante un único comando IPC de diagnóstico,
sin shell, sin backend remoto ni permisos de escritura. Electron facilitaría un
núcleo JavaScript, pero añade Chromium/Node a la distribución. Una aplicación
nativa por SO duplicaría la UI y el mantenimiento. Esta elección es del implementador,
no una aprobación histórica atribuida al usuario.

Vite compila la UI; CSS con tokens semánticos evita añadir un framework visual.
Iconos Lucide (ISC) evitan redistribuir SF Symbols. Vitest/Testing Library verifican
comportamiento y Playwright realiza smoke web. ESLint y TypeScript verifican código.
No se añaden router, store global, SQL, shell plugin, Mise ni gestor de paquetes aún.

## Vertical y límites de confianza
El diagnóstico busca ejecutables con permiso de ejecución en PATH absoluto y rutas
conocidas de macOS/Linux; ignora entradas relativas y directorio actual. Una búsqueda
fallida significa «No encontrado», nunca prueba que una herramienta no esté instalada.
No ejecuta binarios externos, de modo que versión y estado del proceso se muestran
como desconocidos. Consulta sólo puertos fijos en loopback IPv4/IPv6 con timeout.
Un puerto abierto no identifica su propietario ni demuestra salud del servicio.
Todos los servicios encontrados son externos: no se controlan ni se detienen.
La UI web informa que el diagnóstico necesita la aplicación de escritorio y no inventa datos.

## Diseño
Conservar sidebar, búsqueda, tarjetas de servicios, proyectos recientes y accesos.
Original HTML: superficie #202226, sidebar #292c31, bordes suaves, radio 8–13 px,
texto secundario #b6b8c0. Adaptar a tokens, acento púrpura moderado propuesto por docs,
fuentes del sistema, foco visible, movimiento reducido y controles nativos de ventana.
No mostrar avatar, métricas de CPU o proyectos ficticios. Las funciones futuras
tienen pantallas explícitas de alcance, sin botones que simulen operaciones.

## Dependencias, riesgos y decisiones aplazadas
Node 22.23.2 y Xcode están disponibles; Rust/Cargo no están en PATH ni en ~/.cargo.
Este era el estado inicial. Durante la implementación el usuario autorizó instalar
rustup sin sudo ni cambios de perfiles: Rust/Cargo 1.100.1 ya están instalados y
la compilación, pruebas y smoke macOS pasan; ver `../VALIDATION.md`.
No se instala software de sistema sin consentimiento. Tauri requiere Rust y Linux
necesita WebKitGTK 4.1 y bibliotecas de desarrollo. CI probará macOS y Ubuntu;
eso no certifica todas las distribuciones ni arquitecturas.
Objetivo inicial de validación: macOS 13+ y Ubuntu 22.04+; soporte efectivo pendiente
de smoke nativo. Arquitecturas adicionales requieren runner real.
Sin descargas de servicios, privilegios, cambios en hosts, credenciales ni telemetría.
Persistencia, versiones verificadas, control de procesos propios, catálogo, empaquetado,
firma/notarización y política de actualización necesitan fases/ADRs posteriores.
Actualización: el titular confirmó MIT el 2026-11-28; ver LICENSE.
ADR 0002 amplía la detección inicial con sondas de versión y proveedores existentes.

Fuentes técnicas consultadas:
- https://v2.tauri.app/start/prerequisites/
- https://v2.tauri.app/security/capabilities/
- https://v2.tauri.app/develop/configuration-files/
- https://vite.dev/guide/
