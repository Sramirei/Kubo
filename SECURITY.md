# Seguridad

La versión alpha no debe usarse para operar entornos de producción. El núcleo
actual detecta ejecutables, consulta versiones y disponibilidad local con sondas
acotadas; no instala software,
no abre listeners para servicios y no almacena credenciales.

## Reportar una vulnerabilidad
Usa [Report a vulnerability](https://github.com/Sramirei/Kubo/security/advisories/new)
si el reporte privado está habilitado. Si no aparece, contacta al mantenedor por un
canal privado disponible en su perfil de GitHub. No publiques exploits, credenciales
ni rutas privadas en issues públicos. Incluye versión, plataforma, reproducción
mínima e impacto. No hay SLA ni programa de recompensas comprometido.

## Diseño de seguridad
- UI sin shell ni acceso directo al sistema de archivos.
- Un comando IPC de lectura, limitado a la ventana local; CSP restrictiva.
- Rutas de detección fijas o PATH absoluto, sin directorio actual.
- Sólo argumentos fijos de versión/readiness, sin shell, stdin ni entorno heredado.
  Timeout y terminación de grupos de procesos; nunca control de servicios externos.
- Conexiones de diagnóstico limitadas a puertos conocidos en loopback IPv4/IPv6.
- CI de PR sin secretos ni permisos de escritura. Releases sólo por flujo mantenido.

La evolución de instalaciones, privilegios, credenciales, dominios y actualizaciones
deberá ampliar este modelo y sus pruebas. Revisa los límites en docs/VALIDATION.md.
