# Fase 2 — Usar instalaciones existentes en procesos gestionados

La detección ya reutiliza Node/NVM, XAMPP y PostgreSQL sin instalarlos otra vez.
El siguiente paso es operar un proceso propio de Kubo. Esta página es un plan,
no una lista de funciones ya implementadas.

## Primera entrega: Node
1. Elegir uno de los ejecutables detectados, volver a verificar ruta y versión.
2. Iniciar un servidor de prueba propio, sólo loopback y puerto no privilegiado.
   No reemplazar variables o enlaces de NVM ni ejecutar un shell de login.
3. Registrar Child/PID/grupo de proceso y propiedad durante la sesión; detener
   únicamente ese hijo. No matar un proceso ajeno que ocupe el puerto.
4. Estados reales de arranque, ejecución, parada y error; readiness y logs acotados.
5. Pruebas de puerto ocupado, fallo de arranque, salida inesperada, cierre de app,
   reinicio y ausencia de procesos huérfanos, en macOS y Linux.

## Stack XAMPP y PostgreSQL
Los binarios existentes pueden ser proveedores de nuevas instancias gestionadas
con configuración, logs y datos propios en el espacio de Kubo. Su presencia no
autoriza a modificar xamppfiles, el servicio PostgreSQL del instalador o sus datos.
Elegir puertos alternativos cuando ya hay una instancia externa en uso.

Apache/PHP/MariaDB necesitan adaptadores y pruebas de configuración/arquitectura.
XAMPP Intel en Apple Silicon puede depender de Rosetta ya instalada: no instalar
esa dependencia automáticamente. PostgreSQL requiere inicialización y versiones
compatibles en un directorio propio, nunca reutilizar un datadir ajeno por inferencia.

Controlar explícitamente un servicio externo requeriría un diseño de permisos y
una acción consentida por el usuario; no se resuelve enviando sudo desde la UI.
La conexión a bases existentes será otra acción con credenciales suministradas
por el usuario y almacenadas de forma segura, sin leerlas automáticamente de configs.

## Criterio de aceptación
Una persona puede iniciar, observar, detener y reiniciar el proceso creado por Kubo
sin terminal, con evidencia de salud y errores accionables. El smoke demuestra que
Node/NVM, XAMPP y PostgreSQL externos conservan sus archivos y procesos. La gestión
de proyectos, cliente SQL, catálogo, dominios y backups sigue su roadmap posterior.
