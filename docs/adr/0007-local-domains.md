# ADR 0007 — Dominios PHP con Apache propio y resolución explícita

Fecha: 2026-11-29. Estado: decisión de implementación para la vertical solicitada; resolución privilegiada automática pendiente.

## Contexto

El usuario solicita publicar una aplicación PHP mediante un dominio local y su virtual host. Kubo ya usa Rust/Tauri y React, detecta instalaciones existentes y debe conservar los archivos y procesos externos. Se requiere una entrega funcional sin instalar software ni ejecutar acciones privilegiadas. Hay otros cambios simultáneos en bases de datos: este módulo mantiene límites independientes.

## Alternativas y decisión

1. Editar XAMPP y reiniciar su servicio: afecta configuración y proyectos externos y puede necesitar privilegios. No se adopta.
2. Servidor PHP integrado o un proxy presentado como Apache: no cubre virtual hosts Apache ni `.htaccess`; no se adopta como sustituto.
3. Ejecutar el Apache/mod_php existente con configuración y proceso exclusivamente Kubo en loopback y puerto alto: opción implementada. Mantiene compatibilidad con aplicaciones PHP clásicas y front controllers sin apropiarse del servicio externo.

Se usa una instancia Apache por dominio para que iniciar, detener y revertir un dominio no reinicie otros. Se limita a 32 configuraciones y puertos distintos por dominio; no es un servidor de producción.

La resolución es una operación separada. `.localhost` es la opción inicial para navegadores compatibles. `.test` conserva el objetivo R06, pero se muestra como pendiente de resolución hasta encontrar una entrada local. Kubo genera un diff de adición y una reversión con marcador, detecta entradas hosts incompatibles y no escribe `/etc/hosts`. La aplicación privilegiada requiere un futuro helper autorizado con precondiciones verificadas; no se ofrece un botón ficticio de aplicar. La edición manual consentida y revisada fuera de Kubo es el mecanismo disponible en esta entrega.

## Seguridad y estado verificable

- Lista cerrada de proveedores; ninguna ruta de ejecutable ni comando llega desde el frontend.
- Puertos 1024–65535, dominio ASCII `.test`/`.localhost`, rutas canónicas y rechazo de caracteres que cambien la configuración Apache.
- Selección automática de `public/index.php`; rechazo de carpeta pública que escape al proyecto y de framework reconocido sin carpeta pública preparada.
- No se incluyen archivos de configuración Apache del proveedor. `ServerRoot`, runtime, PID y sonda PHP son propios; no se escriben archivos del proyecto.
- `httpd -l` y `httpd -t -f <config>` con sonda existente, sin shell, salida y tiempos acotados. Reversión del archivo propio anterior si falla la validación.
- Proceso en grupo nuevo y primer plano, entorno limpio; solo el `Child` retenido da propiedad de control. No se recupera propiedad mediante PIDs guardados.
- Estado `php_ready` exige una respuesta 200 y cuerpo exacto generado por PHP a una petición con el Host configurado. No equivale a comprobar base de datos, dependencias del proyecto, DNS del SO ni HTTPS.
- Logs PHP redirigidos a stderr y sesiones/subidas/temporales a `php-temp/` propio; no se heredan las rutas de escritura XAMPP. Los datos no vacíos se conservan al eliminar configuración.
- Salida reciente en memoria con buffer de 16 KiB de bytes, drenado continuamente sin archivos de logs que crezcan en disco.
- Eliminar exige detener primero, borra solo archivos propios conocidos y conserva el proyecto. No hay borrado recursivo de carpetas.

## Plan de implementación e integración

1. Validación, proveedores y persistencia JSON atómica en datos de aplicación.
2. Generador de virtual host, prueba sintáctica, lifecycle y prueba PHP real.
3. UI mínima de alta, inicio/parada, estado, error, resolución y eliminación de configuración.
4. Pruebas de validación/persistencia/conflictos; smoke real temporal Apache/PHP y evidencia explícita por plataforma.
5. Integración por coordinador de IPC, permisos, App y cierre de procesos, sin mezclar modificaciones de bases de datos.

## Consecuencias y límites

Se requiere Apache 2.4 con módulos necesarios y mod_php compatibles; no se instala ni se garantiza compatibilidad de instalaciones no probadas. PHP-FPM, TLS, puertos 80/443, DNS wildcard y aplicación privilegiada de hosts quedan pendientes. La app elegida ejecuta código PHP con los permisos del usuario; no constituye un sandbox para proyectos no confiables. `.htaccess` se admite para reglas de front controller y puede cambiar el comportamiento de la aplicación.

Referencia de semántica: [opciones de httpd](https://httpd.apache.org/docs/2.4/programs/httpd.html), [ServerName, DocumentRoot y Directory](https://httpd.apache.org/docs/2.4/mod/core.html). Evidencia y APIs: [DOMAINS.md](../DOMAINS.md).

## Correcciones de auditoría — 2026-12-01

Se amplían entradas a HTML/HTM, manteniendo el requisito de `public/index.php`
para frameworks reconocidos y la sonda independiente PHP del proveedor actual.
Se deniegan extensiones habituales de respaldos y claves, se completan tipos
MIME y se admiten grupos de override y módulos opcionales existentes para
`.htaccess` habitual. No cambia la propiedad de procesos ni se recuperan PIDs.
La supervivencia de Apache tras una terminación forzada (E4) se aborda después
mediante [ADR 0009](0009-domain-process-supervisor.md); hay prueba real macOS y
queda la validación Linux.
