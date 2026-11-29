# Arquitectura propuesta
Estado 2026-11-28: la base de escritorio se concreta en
[ADR 0001](adr/0001-desktop-foundation.md). Tauri/React/Rust están implementados;
los módulos adicionales de este documento siguen siendo propuestas. El primer IPC
es `inspect_environment`, de solo lectura, permitido únicamente a la ventana local.
La detección de proveedores, versiones y disponibilidad se concreta en
[ADR 0002](adr/0002-existing-installations.md): sondas sin shell, acotadas y con timeout.

## Capas
React/TypeScript (UI) → IPC Tauri con comandos tipados → núcleo Rust → adaptadores de plataforma y proveedores de servicios. La UI no ejecuta shell ni accede directamente a secretos. No se necesita un backend remoto.

Módulos: platform (macOS/Linux), service-manager (estado y ciclo de vida), package-manager (manifiestos y descargas), runtime-manager (detección y Mise opcional), project-manager, domain-manager, database-adapters, backup-manager, config-store y diagnostics. Persistencia local (SQLite o configuración estructurada, pendiente de ADR); credenciales en almacén seguro del SO cuando sea posible.

## Instalación y distribución
Evaluar binarios gestionados en directorios propios y proveedores del SO para dependencias externas. Separar recursos de aplicación, configuración y datos persistentes. Detectar instalaciones existentes; no apropiarse de procesos ajenos. DMG para macOS; DEB/RPM/AppImage para Linux como objetivos, no builds existentes. Evaluar ARM64/x86_64, firma/notarización, licencias de redistribución y requisitos WebView.

## Catálogo
Manifiestos versionados: id, versión, plataforma/arquitectura, URL, hash, licencia, dependencias, acciones permitidas, prueba de salud y rollback. Resolución de dependencias, plan previo, aprobación, ejecución por pasos y registro del resultado. No aceptar comandos arbitrarios de manifiestos remotos. Evitar ejecutar como root salvo operación específica justificada y consentida.

## Bases de datos
La primera vertical PostgreSQL implementa sesiones y adaptadores según
[ADR 0003](adr/0003-database-workspace.md). Las credenciales llegan explícitamente
y solo se usan en sesión; núcleo y editor visual separados de la conexión SQL.
[ADR 0005](adr/0005-database-explorer-profiles.md) añade perfiles nativos sin
contraseña, exploración por base/esquema y administración mediante conexión de mantenimiento.
[ADR 0006](adr/0006-secure-automatic-connections.md) amplía ese perfil con contraseña
en Keychain/Secret Service y restauración automática, siempre dentro del núcleo.
[Dominios PHP](DOMAINS.md) usa Apache/mod_php existente con configuración y procesos
propios; no modifica instalaciones externas ni hosts de forma implícita.
El [alcance real](DATABASES.md) distingue esta entrega de los objetivos siguientes.

Interfaz común para conectar, listar, consultar, cancelar y respaldar; capacidades por motor (SQL frente a documentos). Paginación y límites, protección de secretos, consultas parametrizadas donde corresponda, confirmación para operaciones destructivas. Adaptadores de backup específicos; validar restauraciones en entorno aislado.

## Riesgos abiertos
Compatibilidad por distro, permisos de puertos bajos, gestión segura de hosts/resolver, aislamiento de procesos, actualizaciones, licencias de componentes, copias consistentes y mantenimiento de catálogo. Resolver con ADRs y pruebas reales. No prometer soporte universal inicial.
