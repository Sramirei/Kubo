# ADR 0012 — Instalación inicial con paquetes verificados

Fecha: 2026-12-03. Alcance autorizado: asistente de primera apertura descrito por el usuario, sin cambiar Tauri/Rust/React ni ejecutar instalaciones del sistema en esta sesión.

Catálogo compilado, con fuentes/versiones/tamaños/SHA256 fijados. No catálogo remoto modificable ni comandos provenientes de manifiestos. Apache/PHP se construyen desde fuentes verificadas y se incluyen como recursos del paquete Kubo, con avisos/licencias y hashes por arquitectura. Descargas de servidores MySQL oficial y PostgreSQL portable con procedencia pública. Los binarios quedan en componentes privados inmutables; configuración y datos siguen en servicios propios. No se adopta XAMPP/Homebrew/datadirs ajenos.

PHP-FPM amplía los proveedores para el paquete propio y comparte supervisión con Apache. Los proveedores mod_php externos no cambian. MySQL propio usa socket privado y red desactivada durante la configuración inicial; root recibe contraseña por protocolo. No se crea una cuenta de salud sin contraseña. La preparación verifica SQL autenticado con la contraseña transitoria; los reinicios verifican proceso propio + handshake MySQL por socket privado y versión, sin conservar la contraseña administrativa. La conexión TCP sigue exigiendo la contraseña elegida.

El catálogo inicial se habilita por plataforma y artefacto comprobados, no por la existencia de una tarjeta. MariaDB es distinto de MySQL y solo tendrá descarga cuando exista un paquete comprobado. No se finge que la instalación inicial elegida de MySQL instala MariaDB. Actualizaciones y eliminación de datos no forman parte del instalador de versiones nuevas; se conservan límites de datos/confirmación anteriores.

Distribución inicial verificada: macOS aarch64, mínimo15.0, impuesto tanto en
el bundle de Kubo como en la disponibilidad del catálogo. MySQL y PostgreSQL
portables incluyen bibliotecas con requisitos mínimos propios. Linux/Intel se
mantienen sin paquetes habilitados hasta su validación; el build no inventa
artefactos. Cancelar una preparación conserva la instancia fallida y su puerto:
el asistente explica cómo elegir otro puerto para reintentar sin tocar datos.

Validación nativa de cierre: PHP-FPM ejecuta setsid incluso en foreground. En lugar
de asumir que comparte el grupo de Apache, el supervisor crea dos grupos privados.
Conserva el Child de FPM sin recolectarlo (waitid WNOWAIT) hasta enviar TERM/KILL a
su grupo; ese PID retenido impide reutilización durante las señales. Luego recolecta
el hijo. Ningún PID leído de archivo se usa para enviar señales. EOF del propietario
cierra ambos grupos. La aceptación comprueba que FPM no sobrevive a restart/shutdown.
