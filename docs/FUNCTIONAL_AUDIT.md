# Auditoría funcional de Kubo — 2026-11-28

## Estructura y licencia
La raíz vigente contiene directamente package.json, src/, src-tauri/, assets/ y
docs/. Ya no hay una subcarpeta de aplicación Kubo/Kubo. Al revisar el traslado no
existían .git, .github ni .gitignore. Se reconstruyeron los metadatos sin mover ni
eliminar los archivos actuales y se recuperó la base del historial remoto.
Los binarios, node_modules, informes y archivos .env permanecen excluidos de Git.

El usuario confirmó MIT y @Sramirei como revisor inicial. LICENSE contiene el texto
íntegro; package.json/package-lock.json/Cargo.toml y Configuración reflejan MIT.
La incorporación del equipo se hará posteriormente mediante CODEOWNERS y permisos.

## Instalaciones reales observadas en este Mac
| Herramienta | Proveedor | Versión comprobada | Evidencia/estado |
|---|---|---|---|
| Node.js | NVM | 22.23.2 | node --version; disponible como runtime |
| Apache | XAMPP | 2.4.56 | httpd -v; puerto 80 sin respuesta durante la revisión |
| PHP | XAMPP | 8.2.4 | php -n --version; disponible como runtime |
| MySQL compatible | XAMPP / MariaDB | 10.4.28-MariaDB | mysqld --no-defaults --version; puerto 3306 sin respuesta |
| PostgreSQL | Instalador oficial | 18.6 | postgres --version; pg_isready acepta conexiones en 127.0.0.1:5432 |
| Python | PATH/sistema | 3.9.6 | python3 -I -S --version |
| MongoDB | No encontrado | Sin verificar | No se localizó en rutas revisadas; no equivale a desinstalado |

No se leyeron tablas, credenciales o proyectos del usuario. No se arrancaron,
detuvieron, reinstalaron o reemplazaron servicios. La disponibilidad de PostgreSQL
no prueba por sí sola qué instalación es propietaria del listener.

## Defectos confirmados y corregidos
- Se omitían XAMPP, PostgreSQL /Library y NVM fuera del shell interactivo.
- Los ejecutables encontrados no mostraban versiones ni proveedor.
- Se mostraba MySQL sin aclarar que el componente instalado era MariaDB.
- Lenguajes contaba todos los servicios en lugar de los runtimes visibles.
- Faltaban archivos ocultos de Git/CI después de la reubicación.
- La sonda de 1,5 s era insuficiente para XAMPP Intel bajo Rosetta: se midieron
  arranques de 1,85–8,23 s. Se amplió a 12 s sólo para XAMPP en macOS y se
  paralelizaron las siete comprobaciones. Una fixture de arranque lento reprodujo
  el fallo antes del ajuste. El plazo nativo normal sigue siendo 1,5 s.

## Revisión de secciones y controles
| Sección/control | Funciona en esta entrega | Pendiente |
|---|---|---|
| Inicio | Informe real, versiones, proveedor, puertos, detalle y alternativas | Salud de Apache/MySQL, no inferir por puerto |
| Actualizar | Nueva revisión; carga, errores y respuestas obsoletas gestionados | Cancelación física del trabajo nativo no expuesta |
| Buscar | Nombre/puerto; Cmd/Ctrl+K y Escape | Búsqueda de proyectos cuando existan |
| Lenguajes | PHP, Node y Python instalados; filtro y contador | Cambiar versión usada por proyectos |
| Herramientas | Diagnóstico y explicación de su alcance | Consola de logs y herramientas de configuración |
| Configuración | Información de versión, privacidad, plataformas y licencia | Preferencias persistentes |
| Proyectos | Navegación y explicación del alcance | Registrar/arrancar proyectos reales |
| Bases de datos | PostgreSQL: conexión, tablas, estructura, CRUD visual y SQL | Otros motores, respaldos, perfiles persistentes y administración visual avanzada |
| Catálogo | Navegación y explicación del alcance | Instalar/actualizar/verificar paquetes |
| Dominios locales | Navegación y explicación del alcance | .test, resolver, certificados y reversión |
| Iniciar/Detener todo | Deshabilitados explícitamente | Ciclo de vida de procesos propios en fase 2 |
| Marca y favicon | Recursos suministrados integrados | Firma/notarización para distribución |

Reutilizar una instalación aquí significa seleccionarla como proveedor del
diagnóstico y verificar su ejecutable sin duplicarla. La alpha todavía no permite
asignar ese runtime a un proyecto ni gestionar un proceso externo. Eso necesita
el registro de proyectos y adaptadores de ciclo de vida, no un toggle simulado.

## Evidencia y plataformas
Pruebas Rust cubren rutas macOS/Linux mediante fixtures, deduplicación, lectura de
versiones, timeout, grupos de procesos, entorno limpio y sockets reales. Las
pruebas UI cubren carga, error/reintento, resultados obsoletos, proveedor, versión,
disponibilidad, filtro de runtimes y conteo. El smoke Chrome recorre las ocho
secciones, la licencia, búsqueda y dos anchos de ventana.

Los resultados del ejecutable, la UI nativa y GitHub Actions se registran en
VALIDATION.md. Fixtures y Chrome no certifican Linux nativo. Los instaladores
alpha permanecen sujetos a revisión, y los paquetes macOS no tienen Developer ID
ni notarización configurados.
