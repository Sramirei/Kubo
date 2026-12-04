# Instalación inicial del stack

Autorización: el usuario pide dejar lista la instalación tras instalar Kubo (2026-12-03), después de aprobar el asistente gráfico con selección de componentes y preservación de instalaciones existentes. Implementación aditiva en Tauri/Rust/React; sin instalaciones privilegiadas en el equipo de desarrollo.

## Resultado

Primera apertura ofrece preparar Apache/PHP + MySQL y PostgreSQL opcional; Catálogo permite volver a la misma instalación. Plan visible con versiones, origen, licencia, tamaño, directorio privado y puertos. La persona confirma antes de descargar/preparar; no shell/terminal para el usuario. Detectar/reutilizar es distinto de instalar binarios y de crear instancias; nunca adoptar un datadir ni credenciales ajenas.

Apache/PHP se empaquetan desde fuentes verificadas en la compilación de la app. PHP-FPM permite PHP compatible sin depender de mod_php de XAMPP. Los proveedores externos actuales conservan su comportamiento. MySQL usa distribución oficial y PostgreSQL distribución portable con fuentes/procedencia públicas. Catálogo compilado y fijado por versión/arquitectura/SHA256, sin aceptar manifiestos remotos ni URLs/órdenes del renderer. Cada plataforma se habilita solo con artefactos verificables; no atribuir aceptación macOS a Linux/Intel/Windows.

## Seguridad y proceso

Componentes inmutables en app_data/components, datos/configuración en services, staging privado del mismo filesystem; lock exclusivo, IDs cerrados, límites de descarga/expansión/entradas, HTTPS y redirects HTTPS. SHA256 antes de abrir archivos o ejecutar binarios. Extracción rechaza traversal, rutas absolutas, enlaces fuera del paquete, dispositivos, permisos privilegiados y entradas duplicadas; enlaces relativos internos se resuelven antes de publicarlos. Publicación atómica después de versión/arquitectura verificadas; cancelación/fallo borra únicamente su staging. Nunca sobreescribir componentes existentes ni borrar datos como rollback. Metadatos de catálogo autenticados por estar compilados en la app; no confundir hash del proveedor con firma independiente.

Trabajos con progreso real, resultado por componente y cancelación; al cerrar app se cancelan y no publican éxitos tardíos. Reapertura retira solo staging propio interrumpido bajo lock. Contraseñas elegidas se usan únicamente al preparar instancias, sin argv/env/logs/registro; repetir instalación no crea instancias duplicadas silenciosamente. Confirmar parada antes de reemplazar versiones no pertenece a esta entrega: solo instalación nueva lado a lado, sin actualizaciones/migraciones automáticas.

Servicios MySQL propios: inicialización supervisada, red deshabilitada hasta establecer contraseña, bind loopback, socket corto privado, readiness autenticado e identidad de datadir, cierre/reinicio conservando datos. Apache/FPM comparten el grupo/lease supervisor; PHP saludable exige respuesta real, no solo puerto.

## Pruebas y límites

RED/GREEN de entradas, archivos, integridad, extracción maliciosa, cancelación, disco insuficiente y exclusión. HTTP/descarga reales más instalación y arranque en raíces desechables usando exclusivamente paquetes recién adquiridos; puertos aleatorios, jamás personal5432. Verificar persistencia, contraseña, HTTP/PHP, SQL, integridad fallida y fallo parcial. UI con fixtures se documenta separada de pruebas nativas. La VM limpia y plataformas no ejecutadas se mantienen como límites, sin afirmar publicación estable ni que MariaDB y MySQL son el mismo motor. MariaDB requiere paquete validado propio antes de habilitar su descarga; instalación inicial puede usar MySQL.
