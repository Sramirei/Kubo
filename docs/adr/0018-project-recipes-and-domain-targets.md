# ADR 0018 — Recetas de proyecto y tipos de dominio (estático y proxy)

Fecha: 2026-12-07. Estado: implementada en el núcleo; pendiente la interfaz de dominios y la verificación nativa en macOS.

## Contexto

Kubo guardaba el comando de arranque de un proyecto como texto y solo publicaba dominios con PHP. El [diseño aprobado](../superpowers/specs/2026-12-07-project-runtimes-mcp-design.md) pide ejecutar proyectos Vite propios y publicarlos, o publicar carpetas compiladas, sin un ejecutor general de comandos.

## Decisión

### Recetas

1. Solo se admite el script directo `vite` (Vite 8, Node 22.12 o posterior). Kubo construye los argumentos; `startCommand` no se ejecuta.
2. La autorización se liga a una revisión SHA-256 de proveedor, receta, `package.json`, lockfiles y configuración Vite. Un cambio exige revisar de nuevo.
3. El supervisor mantiene un bloqueo sobre el archivo `active` mientras vive. Si queda sin confirmar (apagado o cierre forzado), el usuario puede **Liberar entorno** tras confirmar la comprobación; se rechaza si el bloqueo sigue tomado o el puerto está ocupado. Kubo no señala PIDs guardados.

### Tipos de dominio

1. `target` es `php` (predeterminado), `static { spa }` o `proxy { projectId }`. Los registros anteriores se leen como PHP, y los dominios PHP se guardan sin el campo para que el formato no cambie.
2. **Estático:** se sirve la carpeta elegida, que debe tener `index.html` y no tener `package.json`. Sin `.htaccess`, sin enlaces simbólicos, sin ejecutar PHP y con el mismo bloqueo de archivos privados. El fallback SPA es opcional. Estado `ready`.
3. **Proxy:** el destino sale de una instancia propia en marcha cuya receta autoriza ese dominio y puerto. La interfaz y los agentes no pueden enviar una URL. Apache usa `mod_proxy_http` con `upgrade=websocket` y solo conecta a `127.0.0.1`.
4. El proxy solo se declara listo si la sonda secreta de la instancia responde **a través de Apache**.
5. El dominio toma una concesión sobre el proyecto: no se puede detener el proyecto mientras un proxy lo use. Si el proceso termina solo, Kubo detiene el proxy en su siguiente comprobación (cada segundo).

## Límites conocidos

- El Apache que empaqueta Kubo se compila sin `mod_proxy_http`: el proxy falla con un mensaje claro en ese proveedor hasta publicar un componente nuevo (`scripts/build-stack.mjs` y `build-linux-stack.mjs`). Los estáticos sí funcionan con sus módulos, sin prueba todavía contra ese paquete.
- Entre la salida inesperada del proyecto y la siguiente comprobación, Apache sigue apuntando al puerto; otro proceso local que lo ocupe en ese intervalo recibiría las peticiones.
- Cada WebSocket o SSE ocupa un worker `prefork`; hay 32 por dominio proxy y las conexiones inactivas se cierran a los 300 s.
- La interfaz de dominios todavía no envía `target` ni reconoce el estado `ready`; no debe publicarse una versión con dominios no PHP hasta completar ese paso.
- Solo HTTP en puertos altos. HTTPS y puertos 80/443 siguen en [ADR 0016](0016-ports-and-local-https.md).
