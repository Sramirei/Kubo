# Contexto de producto
Fecha de consolidación: 28 de noviembre de 2026.

## Estado actualizado de implementación
La raíz contiene directamente la aplicación Tauri 2/Rust + React/TypeScript.
MIT está confirmada y @Sramirei es el revisor inicial. El diagnóstico reutiliza
instalaciones existentes, verifica versiones y disponibilidad PostgreSQL sin
controlar procesos externos. Ver [auditoría funcional](FUNCTIONAL_AUDIT.md),
[ADR de proveedores](adr/0002-existing-installations.md) y [evidencia](VALIDATION.md).
Los apartados siguientes conservan el contexto inicial y propuestas de fases futuras.

## Visión
Una app de escritorio que simplifica preparar y operar entornos de desarrollo local desde una interfaz visual. Inspiración funcional: XAMPP (arrancar servicios sin configuración manual) y DBeaver/phpMyAdmin (administrar bases de datos desde un lugar).

## Acuerdos recuperados
- Nombre actual solicitado: Kubo. Referencias anteriores: StackDock.
- Gratuito, open source, local, sin cuentas, sin depender de Docker ni exigir terminal al usuario.
- Primera versión para macOS y Linux.
- Apache/PHP y MySQL como experiencia inicial tipo XAMPP; dominios .test automáticos, PostgreSQL, MongoDB, SQLite, backups sin límite artificial, detección de lenguajes existentes y catálogo de instalación gráfica.
- Estética aprobada minimalista oscura, inspirada en iOS/macOS.

## Propuestas técnicas previas (validar antes de congelar)
Rust + Tauri 2 + React/TypeScript; Mise para runtimes cuando resulte compatible; empaquetado DMG, DEB, RPM y AppImage; MIT. React dibuja la interfaz del escritorio mediante WebView: no requiere publicar una web.

## Alcance de este traslado
No es una transcripción literal completa. Se recuperaron el prototipo HTML y dos imágenes originales; el resto es una consolidación del contexto disponible. No se han definido aún versiones soportadas, arquitectura de instalación ni política final de licencia.
