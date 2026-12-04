# ADR0013 — Linux portable y prerelease para testers

Fecha2026-12-04. Solicitud explícita: instalar el stack en Linux desde un equipo
sin servidores y publicar una versión descargable para pruebas.

Se mantiene el almacén/controlador/IPC de ADR0012. En Ubuntu22.04 x86_64 se construyen
Apache/PHP y PostgreSQL desde fuentes oficiales verificadas. MySQL usa el archivo
mínimo oficial SHA256 fijado, convertido a gzip antes de distribuir. Los tres son
recursos de Kubo con catálogo compilado, se preparan privadamente y funcionan sin
Docker/compilador/servidores preinstalados. El usuario confirma el destino/selección.

Bibliotecas dinámicas externas a glibc se copian a runtime/lib con RPATH relativo,
avisos y procedencia Ubuntu. No se reubica glibc ni el loader. La base es glibc2.35
(Ubuntu22.04), con aceptación adicional24.04. El DEB debe declarar sus dependencias
de escritorio; servidores y sus bibliotecas ya están incluidos.

La prueba real rechazó la distribución Linux PostgreSQL inicialmente evaluada:
libstdc++ exigía GLIBC2.36. Se sustituyó por fuente PostgreSQL18.7 oficial con hash
publicado. La comprobación libpq también rechazó el enlace estático con OpenSSL
porque incorporaba pthread_exit; se utiliza OpenSSL compartido de la base Ubuntu,
reubicado como biblioteca privada, conservando la comprobación original de libpq.
No se omite ningún test de compatibilidad para ocultar esos fallos.

Publicación0.2.0-alpha.1 como prerelease, DEB y DMG ARM exclusivamente. Los jobs
verifican instalador real, SQL/HTTP, reinicio/cierre, WebKit y nueva instalación
DEB. El release solo reutiliza un draft/tag si pertenece al mismo commit, verifica
bytes/version/arquitecturas y adjunta BUILD.json/SHA256SUMS. Firma/notarización,
Intel, Windows, Linux ARM, RPM/AppImage, MariaDB instalable y otros huecos siguen
fuera de esta alpha. El propietario autorizó expresamente la publicación para testers.
