<p align="center"><img src="public/brand/logo-on-dark.webp" width="400" alt="Kubo" /></p>

# Kubo

**Tu entorno de desarrollo local, en un solo lugar.** Aplicación de escritorio
gratuita y de código abierto para proyectos, dominios locales, servicios y bases de
datos. Local-first, sin cuentas y sin Docker obligatorio. macOS y Linux primero;
Windows en vista previa.

> Kubo está en **alpha**. Úsalo con proyectos y datos de prueba o con respaldos.

![Inicio de Kubo con los servicios detectados](docs/img/inicio.png)

Las capturas son de la aplicación nativa en Linux (versión 0.3.0-alpha.1) sobre una
máquina desechable: Apache, PHP y MariaDB reales, con un proyecto y datos de
demostración creados para la captura.

## Contenido

[Descargar](#descargar) · [Qué puedes hacer](#qué-puedes-hacer) ·
[Primeros pasos](#primeros-pasos) · [Qué falta](#qué-falta) ·
[Desarrollar](#desarrollar) · [Colaborar](#colaborar) · [Documentación](#documentación)

## Descargar

Todos los instaladores están en [GitHub Releases](https://github.com/Sramirei/Kubo/releases),
con `SHA256SUMS.txt` y `BUILD.json` (commit y ejecución que los generó).
La publicación conjunta también guarda los mismos archivos en [GitHub Packages](https://github.com/Sramirei/Kubo/pkgs/container/kubo-installers), como un artefacto OCI; no requiere Docker para usar Kubo. `PACKAGES.json` identifica su digest.

| Sistema | Archivo | Estado |
|---|---|---|
| macOS 15+ Apple Silicon | [Kubo_0.3.0-alpha.3_aarch64.dmg](https://github.com/Sramirei/Kubo/releases/download/v0.3.0-alpha.3/Kubo_0.3.0-alpha.3_aarch64.dmg) | Alpha, sin firma ni notarización |
| Ubuntu 22.04 / 24.04 x86_64 | [Kubo_0.3.0-alpha.3_amd64.deb](https://github.com/Sramirei/Kubo/releases/download/v0.3.0-alpha.3/Kubo_0.3.0-alpha.3_amd64.deb) | Alpha, sin firma |
| Windows x64 | [Kubo_0.3.0-alpha.3_x64-setup.exe](https://github.com/Sramirei/Kubo/releases/download/v0.3.0-alpha.3/Kubo_0.3.0-alpha.3_x64-setup.exe) | Vista previa, sin firma; sin servidores propios ni dominios |

La versión conjunta publicada es [**0.3.0-alpha.3**](https://github.com/Sramirei/Kubo/releases/tag/v0.3.0-alpha.3).
Los instaladores y sus metadatos se verificaron mediante descarga pública desde
Releases y Packages. [Estado actual y pendientes](docs/STATUS_2026-12-11.md).
Las versiones anteriores conservan sus adjuntos originales.

Instalación paso a paso y límites: [guía de instalación](docs/INSTALLATION.md).
Para probar y reportar: [guía para testers](docs/TESTING.md).

## Qué puedes hacer

### Proyectos

Registra carpetas con su tecnología, comando de arranque y notas, y crea un dominio
desde ellas. En macOS/Linux puedes revisar e iniciar scripts directos `vite` con Node 22.12+ y Vite 8 ya instalados. Otros comandos quedan como notas; Kubo no instala dependencias del proyecto.

![Pantalla de proyectos](docs/img/proyectos.png)

### Dominios locales PHP

Un Apache propio por dominio en `127.0.0.1`, con `*.localhost` o `*.test`. Para
`.test` Kubo muestra la línea de `hosts` y solo la aplica con la autorización del
sistema. La URL conserva el puerto. [Guía de dominios](docs/DOMAINS.md).
Kubo también detecta, sin modificarlos, los sitios locales que ya tienes (hosts, Apache,
Nginx, Valet/Herd), permite importarlos y editar carpeta, puerto y proveedor de los suyos.

![Dominio PHP en ejecución](docs/img/dominios.png)

Memoria, subidas, tiempo de ejecución, errores y zona horaria se ajustan por
dominio sin tocar el `php.ini` del sistema.

![Valores PHP por dominio](docs/img/dominio-php.png)

### Bases de datos

PostgreSQL, MySQL/MariaDB, SQLite y MongoDB, cada uno con su propio adaptador.
Conexiones locales, exploración, edición, consultas y respaldos según el motor.
[Guía](docs/DATABASES.md).

Para MySQL/MariaDB, lo más usado de phpMyAdmin: filas y estructura, SQL, CSV,
**importar y exportar `.sql`**, **usuarios y privilegios**, procesos y variables.
[Guía MySQL](docs/MYSQL.md) · [comparación](docs/PHPMYADMIN_PARITY.md).

![Tabla MariaDB en Kubo](docs/img/mysql-tabla.png)
![Usuarios y privilegios](docs/img/mysql-usuarios.png)

### Servicios, catálogo y diagnóstico

- Detección de Apache, PHP, MySQL/MariaDB, PostgreSQL, MongoDB, Node.js y Python.
- Instancias propias de Apache/PHP, MySQL y PostgreSQL: preparar, iniciar,
  detener, reiniciar y ver logs, con datos separados. [Servicios](docs/SERVICES.md).
- Los servicios externos se detectan, pero Kubo no los arranca ni los detiene.
- Agentes de IA mediante MCP, con permisos por recurso. Pueden proponer iniciar, publicar y detener proyectos Vite; cada plan se aprueba o rechaza en Kubo (macOS y Linux, experimental). [MCP](docs/MCP.md).

### Configuración

Sección de inicio y rutas reales donde Kubo guarda perfiles, servicios, dominios y
componentes.

![Configuración y carpetas](docs/img/configuracion.png)

## Primeros pasos

1. Instala el paquete de tu sistema y abre Kubo. El asistente ofrece preparar los
   componentes incluidos o disponibles; puedes omitirlo con **Más tarde**.
2. En **Inicio**, crea o arranca tus instancias.
3. En **Proyectos**, agrega la carpeta de tu proyecto y pulsa **Crear dominio**.
4. En **Dominios locales**, pulsa **Iniciar** y después **Abrir en navegador**.
5. En **Bases de datos**, elige el motor y crea una conexión local.

## Qué falta

- HTTPS y URLs sin puerto (80/443); nombres con certificado local.
- Ejecución de proyectos Node distintos del script directo Vite y soporte de otros runtimes.
- Instalar MariaDB desde el catálogo; actualizar y desinstalar componentes.
- Windows: servidores propios, dominios y MCP.
- Instaladores para Mac Intel y Linux ARM; firma, notarización y actualizador.
- Conexiones remotas a bases de datos.
- Aceptación en equipos reales del diálogo de autorización `.test`.

Detalle en la [auditoría](docs/AUDITORIA_2026-12-05.md), el
[roadmap](docs/ROADMAP.md) y la [evidencia de validación](docs/VALIDATION.md).

## Desarrollar

Requisitos: Node 22.12+, Rust 1.100.1 y las
[dependencias de Tauri](https://v2.tauri.app/start/prerequisites/) de tu sistema.

```sh
git clone https://github.com/Sramirei/Kubo.git
cd Kubo
npm ci
npm run desktop      # aplicación nativa
npm run dev          # solo la vista web (no accede al sistema)
```

Pruebas:

```sh
npm test             # unitarias de interfaz y scripts
npm run lint
npm run build
npm run test:e2e     # Playwright; la suite completa tarda unos 20 minutos
npm run test:native  # Rust
```

Más detalle: [desarrollo](docs/DEVELOPMENT.md), [estructura](docs/STRUCTURE.md),
[arquitectura](docs/ARCHITECTURE.md) y [decisiones (ADR)](docs/adr/).

## Colaborar

El camino corto: **clonar → crear una rama → programar con pruebas → enviar un PR →
revisión**.

```sh
git switch -c feat/mi-cambio      # o fixed/mi-correccion
# …cambios y sus pruebas…
git commit -m "feat: describe el cambio"
git push -u origin feat/mi-cambio # y abre el pull request hacia main
```

Reglas de los PR:

- **El código nuevo o corregido lleva pruebas** de la misma área; lo comprueba el
  check automático `pr-rules`.
- CI en verde, aprobación de un propietario de código y conversaciones resueltas.
- Título en formato Conventional Commits; capturas si cambia la interfaz.

Guía completa, paso a paso: **[CONTRIBUTING.md](CONTRIBUTING.md)** ·
[Gobernanza](GOVERNANCE.md) · [Código de conducta](CODE_OF_CONDUCT.md) ·
[Seguridad](SECURITY.md).

## Documentación

| Tema | Documento |
|---|---|
| Objetivo y requisitos | [Contexto](docs/PROJECT_CONTEXT.md), [requisitos](docs/REQUIREMENTS.md) |
| Uso | [Instalación](docs/INSTALLATION.md), [servicios](docs/SERVICES.md), [dominios](docs/DOMAINS.md) |
| Bases de datos | [General](docs/DATABASES.md), [MySQL](docs/MYSQL.md), [SQLite](docs/SQLITE.md), [MongoDB](docs/MONGODB.md), [respaldos PostgreSQL](docs/POSTGRES_BACKUPS.md) |
| Diseño | [Sistema de diseño](docs/DESIGN_SYSTEM.md), [marca](docs/BRANDING.md) |
| Proyecto | [Changelog](CHANGELOG.md), [publicar versiones](docs/RELEASING.md), [GitHub](docs/REPOSITORY_SETUP.md), [dependencias](docs/DEPENDENCIES.md) |

Los materiales históricos StackDock en `docs/mockups/` se conservan como referencia.
No se redistribuyen fuentes propietarias de Apple.

## Licencia

[MIT](LICENSE) — Copyright (c) 2026 Sebastian Ramirez y contribuidores de Kubo.
