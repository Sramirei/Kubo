<p align="center"><img src="public/brand/logo-on-dark.webp" width="400" alt="Kubo" /></p>

# Kubo

**Tu entorno de desarrollo local, en un solo lugar.** Una aplicación de escritorio
para preparar y gestionar herramientas de desarrollo con una experiencia visual
simple, inspirada en macOS e iOS. Gratuita, local-first y sin cuentas obligatorias.
macOS y Linux son las primeras plataformas; Docker no es un requisito.

## Windows — preview 0.2.0-alpha.2

[Descargar instalador Windows x64](https://github.com/Sramirei/Kubo/releases/download/v0.2.0-alpha.2/Kubo_0.2.0-alpha.2_x64-setup.exe)
· [Notas y checksums](https://github.com/Sramirei/Kubo/releases/tag/v0.2.0-alpha.2).
Es un preview sin firma, probado en runner Windows Server 2022; Windows 11 real
y los servidores propios, dominios y MCP Windows siguen pendientes. No requiere
terminal para instalar o usar la aplicación. macOS y Linux conservan los
instaladores 0.2.0-alpha.1 descritos a continuación.

Kubo busca combinar la facilidad de XAMPP con gestión de runtimes, proyectos,
dominios locales y bases de datos. La alpha inicial es una vertical funcional
de diagnóstico; el código fuente incorpora ahora el administrador local de bases de datos con cuatro motores.

## Pruebas públicas — 0.2.0-alpha.1

Esta prerelease permite probar el instalador inicial en **Ubuntu
22.04/24.04 x86_64** y **macOS Apple Silicon15+**. Descargas oficiales en
[GitHub Releases](https://github.com/Sramirei/Kubo/releases), con checksums y commit
identificable. [Guía para testers](docs/TESTING.md) y [límites/evidencia](docs/VALIDATION.md).
No necesitas instalar Apache, PHP, MySQL, PostgreSQL, XAMPP ni Docker previamente:
el asistente prepara instancias privadas. Esta alpha no implica paridad completa
con XAMPP/phpMyAdmin ni compatibilidad con todas las distribuciones Linux.

## Qué funciona hoy

- App Tauri 2/Rust + React/TypeScript con tema oscuro, teclado y búsqueda.
- Asistente inicial y Catálogo: Apache/PHP incluido, MySQL descargable y PostgreSQL opcional, con instancias propias. Validado en macOS Apple Silicon 15+ y Ubuntu 22.04/24.04 x86_64; Linux incluye los tres componentes. [Instalación y límites](docs/INSTALLATION.md).
- Detección de ejecutables Apache, PHP, MySQL, PostgreSQL, MongoDB, Node.js y Python.
- Comprobación de puertos locales y detalle de la evidencia encontrada.
- Carga, error, reintento y actualización; sin datos de demostración como fallback.
- En código fuente: PostgreSQL, SQLite, MySQL/MariaDB y MongoDB con espacios propios,
  datos reales, estructura, consultas y respaldos según las capacidades del motor.
  MCP M1 en código fuente permite diagnóstico, estructura PostgreSQL seleccionada
  y propuestas SQL revisables desde agentes externos; [uso y límites](docs/MCP.md).
  PostgreSQL añade restricciones, roles y conexión automática segura; MongoDB usa
  documentos BSON, no SQL. [Uso, pruebas y límites](docs/DATABASES.md).

Un ejecutable detectado no demuestra que esté activo. Un puerto abierto no
identifica al programa que lo utiliza. Kubo consulta versiones con argumentos fijos, salida acotada y timeout; verifica
disponibilidad PostgreSQL con pg_isready sin credenciales. Los procesos externos
no se arrancan ni detienen. Se reconocen XAMPP, PostgreSQL del instalador y NVM,
además de las rutas estándar. Consulta el [alcance probado](docs/FUNCTIONAL_AUDIT.md).

## Hacia dónde va

| Etapa | Entrega |
|---|---|
| 1 · Fundaciones | Escritorio, navegación, diagnóstico, CI y distribución alpha |
| 2 · Servicios | Procesos gestionados, inicio/parada, logs, salud; después Apache/PHP/MySQL |
| 3 · Proyectos y runtimes | Carpetas, configuración, versiones y catálogo verificado |
| 4 · Dominios | .test, resolución local y reversión de cambios propios |
| 5 · Bases de datos | MySQL/SQLite primero, consultas y backups; luego otros motores |
| 6 · Distribución estable | Compatibilidad, accesibilidad, firma, instaladores y actualizaciones |

Las pantallas futuras explican su alcance. Todavía no hay instalación ni gestión general
de servicios externos ni proyectos persistentes. La resolución .test con autorización del sistema está en código fuente, pendiente de aceptación nativa.
Los cuatro adaptadores y sus respaldos están en código fuente; no están incluidos
en los instaladores alpha anteriores. Las conexiones remotas siguen fuera del administrador local.
Dominios PHP en código fuente reutiliza Apache/mod_php existente con virtual hosts propios y puertos locales; consulta [uso y límites](docs/DOMAINS.md).
No uses la alpha como gestor de producción. [Roadmap](docs/ROADMAP.md) ·
[Requisitos](docs/REQUIREMENTS.md) · [Evidencia actual](docs/VALIDATION.md).

## Instalar

Los instaladores se preparan como borradores y se publican después de revisión.
Consulta [Releases](https://github.com/Sramirei/Kubo/releases) y la
[guía de instalación](docs/INSTALLATION.md). Objetivos de la primera matriz:
DMG para macOS Apple Silicon/Intel y DEB/RPM/AppImage para Linux x86_64.
La primera alpha [v0.1.0-alpha.1](https://github.com/Sramirei/Kubo/releases/tag/v0.1.0-alpha.1)
ya está publicada con cinco instaladores y checksums. Los paquetes macOS no tienen
firma Developer ID ni notarización; revisa las notas y los checksums antes de instalar.

## Desarrollar

Requiere Node 22.12+, Rust/Cargo 1.100.1 y las
[dependencias de Tauri](https://v2.tauri.app/start/prerequisites/) de tu SO.

```sh
git clone https://github.com/Sramirei/Kubo.git
cd Kubo
npm ci
npm run desktop
```

El launcher localiza rustup sin editar perfiles de shell. No hay secretos ni
variables de cuenta que configurar. Para la vista web de desarrollo:
`npm run dev`, después http://127.0.0.1:1420; esa vista no accede al sistema.
La raíz del repositorio contiene package.json: ejecuta los comandos desde esa carpeta.

```sh
npm test
npm run lint
npm run build
npm run test:native
npm run tauri -- build --ci
```

[Guía de desarrollo y pruebas](docs/DEVELOPMENT.md) ·
[Estructura y funcionamiento](docs/STRUCTURE.md) ·
[Arquitectura](docs/ARCHITECTURE.md) · [ADR inicial](docs/adr/0001-desktop-foundation.md).

## Contribuir

Los issues y PR de la comunidad son bienvenidos. Primero lee
[CONTRIBUTING.md](CONTRIBUTING.md). Los cambios se integran con aprobación de un
propietario de código, CI y conversaciones resueltas; el pipeline no sustituye
la decisión de los mantenedores. [Gobernanza y equipo](GOVERNANCE.md) ·
[Código de conducta](CODE_OF_CONDUCT.md) · [Seguridad](SECURITY.md).

## Documentación

- [Objetivo y contexto](docs/PROJECT_CONTEXT.md), [plan](docs/IMPLEMENTATION_PLAN.md).
- [Diseño](docs/DESIGN_SYSTEM.md), [revisión](docs/DESIGN_REVIEW.md), [marca](docs/BRANDING.md).
- [Dependencias y licencias de terceros](docs/DEPENDENCIES.md).
- [Administrador de bases de datos](docs/DATABASES.md), [agentes MCP](docs/MCP.md).
- [Instalar](docs/INSTALLATION.md), [preparar releases](docs/RELEASING.md), [changelog](CHANGELOG.md).
- [Configuración de GitHub](docs/REPOSITORY_SETUP.md), [resultados y límites](docs/VALIDATION.md).

Los materiales históricos StackDock en docs/mockups/ se conservan como referencias.
Los originales de la nueva marca están en assets/brand/sources/ con hashes de
procedencia. No se redistribuyen fuentes propietarias de Apple.

## Licencia

[MIT](LICENSE) — Copyright (c) 2026 Sebastian Ramirez y contribuidores de Kubo.
Las contribuciones son bienvenidas y se revisan según GOVERNANCE.md.

### Instancias propias (B1)

Inicio permite preparar/iniciar/detener/reiniciar MySQL, PostgreSQL y Apache/PHP
propios, individualmente o en grupo, con logs y datos separados. El asistente
instala sus paquetes; también permite proveedores existentes compatibles.
[Uso y límites](docs/SERVICES.md).
