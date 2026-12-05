# Auditoría de Kubo — 2026-12-05

Base revisada: `fixed/windows-installer` (`1801d6d`, 0.2.0-alpha.2). Correcciones en
`fixed/local-domains`. Revisión a fondo en dominios; el resto, por pruebas,
historial, documentación y búsquedas dirigidas, no línea por línea.

## Ramas, commits y forma de trabajo
Foto previa a las correcciones.
- 35 commits entre el 28-11 y el 05-12; tags `v0.1.0-alpha.1`, `v0.2.0-alpha.1`,
  `v0.2.0-alpha.2` publicados como prerelease. Un PR (#1, integrado); sin issues abiertos.
- `main` (`11db734`) está 9 commits por detrás de `fixed/windows-installer`.
- Las demás ramas remotas no tienen commits propios frente a `main`. En local hay
  ramas sin trabajo propio (`fixed/column-structure-editor`, `fixed/first-run-installer`,
  `fixed/managed-services`, `fixed/mcp-m1`) y un worktree de Kilo marcado *prunable*.
- Los últimos commits con código llevan `[skip ci]` (`3ccc3d5`, `0259df2`, `56a13ce`):
  cambian diagnóstico, sondas Windows y versión, y `Kubo checks` no consta sobre ellos.
- Patrón: ramas `feat/…` y `fixed/…`; commits convencionales en inglés; interfaz y
  documentación en español; ADR y plan antes de cambios grandes; evidencia en
  VALIDATION; brechas conocidas como `test.fail`.

## Hallazgos corregidos en `fixed/local-domains`
| Prioridad | Hallazgo | Evidencia |
|---|---|---|
| Alta | `.test` no se podía habilitar desde la app | `test.fail` R06 y `applied` siempre falso |
| Alta | PHP-FPM propio perdía `Authorization` (APIs con token) | Reproducido con Apache + PHP-FPM 8.3: vacío sin `CGIPassAuth`, correcto con él |
| Media | Entradas hosts más allá de 128 KiB no se detectaban | Lectura truncada; prueba nueva |
| Media | Eliminar un dominio FPM dejaba archivos; cada arranque creaba carpeta en `/tmp` | Lista de borrado incompleta e identificador nuevo por arranque |
| Baja | Faltaban tipos MIME (PDF, TXT, XML, WASM, etc.) | `TypesConfig /dev/null` |
| Baja | El formulario proponía siempre el puerto 8088 | Segundo dominio chocaba |
| Dependencias | `npm audit`: 1 crítica (`cross-spawn`) y 1 baja, solo desarrollo | Lockfile actualizado, 0 avisos |

## Estado de los pendientes (actualizado el mismo día, 0.3.0-alpha.1)
| # | Pendiente original | Estado |
|---|---|---|
| 1 | Probar el diálogo `.test` en macOS y Linux reales | **Abierto**: requiere equipos reales |
| 2 | Unificar ramas en `main` | Hecho; la CI sobre el resultado corre al publicar |
| 3 | Dominios en 80/443 y HTTPS local | **Abierto**: propuesta en [ADR 0016](adr/0016-ports-and-local-https.md), requiere decisión |
| 4 | PHP sin mod_php en proveedores externos y sitios sin PHP | **Abierto** |
| 5 | Proyectos (R03) y Configuración (R10) | Proyectos hecho. Configuración muestra carpetas y preferencia de inicio; cambiar rutas sigue como brecha |
| 6 | MariaDB instalable, actualizar/desinstalar componentes, Linux ARM e Intel Mac | **Abierto**: requiere paquetes con origen y hash verificados por plataforma |
| 7 | Firma, notarización; Windows con servidores, dominios y MCP | **Abierto**: certificados del propietario y equipos Windows |
| 8 | Documentos desactualizados | Hecho |

## Paridad funcional
Referencias: funciones conocidas de XAMPP y árbol de código de phpMyAdmin
(`src/Controllers`) y DBeaver (`plugins/`). No implica paridad ni copia de código.

| Función | Referencia | Kubo |
|---|---|---|
| Iniciar/detener Apache, PHP, MySQL, logs | XAMPP | Instancias propias (macOS ARM, Ubuntu x64); MariaDB pendiente |
| Editar `php.ini` | XAMPP | Valores comunes por dominio; `httpd.conf` y `my.cnf` faltan |
| Elegir versión y extensiones de PHP | XAMPP | Falta |
| Arranque automático, FTP, correo de pruebas | XAMPP | Falta |
| Virtual hosts y nombres locales | XAMPP (manual) | Disponible con puerto, `.localhost` y `.test` |
| Usuarios y privilegios MySQL/MariaDB | phpMyAdmin | Implementado por base |
| Importar/exportar `.sql` MySQL | phpMyAdmin | Implementado |
| Procesos, variables y estado del servidor | phpMyAdmin | Implementado |
| Búsqueda en datos, buscar y reemplazar | phpMyAdmin | Falta |
| Vistas, rutinas, triggers y eventos con formularios | phpMyAdmin | PostgreSQL: catálogo y SQL; MySQL: SQL |
| Diseñador/diagrama ER | phpMyAdmin, DBeaver | Diagrama PostgreSQL; sin MySQL/SQLite |
| Autocompletado SQL y plan `EXPLAIN` visual | DBeaver | Falta |
| Túnel SSH, TLS y conexiones remotas | DBeaver | Falta; solo loopback |
| Transferencia entre bases, comparación, tareas programadas | DBeaver | Falta |
| Gráficas y paneles de resultados | DBeaver | Falta |

Siguiente tanda sugerida: búsqueda en datos, `EXPLAIN`, HTTPS local (ADR 0016) y
MariaDB instalable.

## Ingeniería inversa con REA
Se ejecutó `rea-agents` 7.0.0 en un entorno aislado, sin `setup`, con
`analyze-javascript-application` sobre el JavaScript de phpMyAdmin. La salida es
estática, parcial (alcanzó el límite de nodos) y no describe funciones del servidor
PHP. phpMyAdmin y DBeaver publican su código, que es mejor fuente que descompilar.
Los binarios de XAMPP no se analizaron: no estaban disponibles y el análisis nativo
requiere Ghidra, Hopper, IDA o Kuna. Kubo es MIT: no se copió código; phpMyAdmin y
XAMPP incluyen componentes GPL, así que solo se toman comportamientos como referencia.

## Pruebas de esta revisión (Ubuntu 24.04, nube)
Resultados en VALIDATION.md. Rust se compiló con 1.97 usando `--ignore-rust-version`
(el proyecto pide 1.100). No hubo pruebas en macOS ni en la ventana nativa.
