# Changelog

## Sin publicar

### Corregido
- Proyectos, Dominios, Configuración, PostgreSQL y MongoDB ya no muestran una lista
  vacía cuando la lectura falla: indican el error y cómo reintentar.
- Inicio muestra los últimos proyectos registrados en lugar de un texto fijo.
- Los errores de Proyectos, servicios e instalador usan un color legible común.
- Inicio, servicios y dominios ya no niegan el instalador ni describen Kubo como
  un diagnóstico de solo lectura.

## 0.3.0-alpha.3 — 2026-12-11 · alpha publicada

### Nuevo
- Distribución: instaladores idénticos en Releases y GitHub Packages (artefacto OCI), con verificación de descarga y digest.
- Proyectos: iniciar y detener proyectos Vite desde Kubo, y publicarlos con dominios proxy o
  como carpeta estática (ADR 0018).
- Agentes: un cliente MCP con permiso puede proponer iniciar, publicar y detener un proyecto;
  cada plan se aprueba o rechaza en Configuración (ADR 0019).
- Dominios: la sección «Detectados en tu equipo» muestra los sitios locales que ya
  existen (hosts, virtual hosts de Apache y Nginx, Valet/Herd) sin modificarlos, con
  origen y opción de importarlos a Kubo (ADR 0017).
- Dominios: **Editar** cambia carpeta, puerto y proveedor Apache/PHP de un dominio
  detenido.

### Entrega y verificación
- Instaladores originales del commit `09ff0b9` publicados sin reconstruirlos ni reasignar el tag.
- Recuperación de publicación mediante ORAS compatible con su acción fijada y gates de identidad/aceptación; procedencia en `RECOVERY.json`.
- SHA256 y descargas anónimas de Releases y Packages comprobados para los tres instaladores.
- Windows exige controles reales de la interfaz antes del cierre; conserva evidencia UIA y captura. CDP queda opcional y limitado al runner.
- La descarga de fuentes Apache usa el archivo oficial conservando versión e integridad.
- Guías de instalación, bases de datos y estado actualizadas; limitaciones y cuatro brechas esperadas documentadas.

## 0.3.0-alpha.2 — candidata, 2026-12-07

- Corrección del cierre y limpieza del smoke nativo Linux, con pruebas de proceso real.
- Funciones Unix de hosts/PHP-FPM excluidas de la compilación Windows.
- Recuperación de la publicación conjunta sin cambiar el tag del intento 0.3.0-alpha.1.
- Conserva el alcance funcional de 0.3.0-alpha.1; no añade HTTPS ni MCP operativo.


## 0.3.0-alpha.1 — 2026-12-05

### Nuevo
- MySQL/MariaDB: importar y exportar `.sql`, usuarios y privilegios, procesos,
  variables y estado del servidor.
- Proyectos: registro de carpetas con tecnología, comando y notas, y creación de
  dominios desde ellas.
- Configuración: sección de inicio y rutas donde Kubo guarda sus archivos.
- Dominios: valores de PHP por dominio; `.test` aplicando y quitando la línea de
  Kubo en `hosts` con autorización del sistema (ADR 0015).
- Colaboración: guía de contribución y check `pr-rules`, que exige pruebas.
- Publicación conjunta macOS, Linux y Windows (vista previa).

### Correcciones
- Entradas hosts no detectadas en archivos mayores de 128 KiB.
- PHP-FPM instalado por Kubo descartaba el encabezado `Authorization`.
- Al eliminar un dominio PHP-FPM quedaban archivos, y cada arranque creaba una
  carpeta nueva en `/tmp`.
- Tipos MIME ausentes (PDF, TXT, XML, WASM, manifiesto web, audio y vídeo).
- El formulario de dominios propone un puerto libre.
- Dependencias de desarrollo con avisos de `npm audit`.

## 0.2.0-alpha.2 — 2026-12-05 · Windows preview

- Primer instalador NSIS x64 por usuario, con WebView2 mediante bootstrapper.
- Detección real de ejecutables Windows, sondas acotadas con Job Objects y
  credenciales en Windows Credential Manager.
- Pruebas nativas de instalación en ruta Unicode, apertura/cierre y
  desinstalación conservando datos en Windows Server 2022.
- Preview sin firma: Windows 11 real, servidores propios, dominios y MCP Windows
  siguen pendientes. No se promete paridad con macOS/Linux.
- Publicación exclusiva Windows; los instaladores macOS/Linux 0.2.0-alpha.1
  permanecen disponibles sin sustituir sus archivos.

## 0.2.0-alpha.1 — 2026-12-04

- Asistente inicial y catálogo con Apache/PHP, MySQL y PostgreSQL opcional;
  Linux x86_64 incluye paquetes privados y bibliotecas portables.
- Controles de servicios propios con salud, logs, cierre supervisado y persistencia.
- Editores PostgreSQL, MySQL/MariaDB, SQLite y MongoDB, más MCP M1 con permisos
  por recurso y propuestas SQL revisables.
- Instaladores para pruebas macOS ARM15+ y Ubuntu22.04/24.04 x86_64, guía de
  testers, reporte de alpha, checksums y procedencia del build.
- Sin promesa de estabilidad/paridad, firma/notarización ni otras plataformas.


## Sin publicar
- Contraseñas en Keychain/Secret Service, conexión automática y reintento por perfil sin exponer secretos en UI/IPC.
- Asistentes de tablas/esquemas, edición visual de columnas/índices y catálogo real de restricciones/FK.
- Dominios PHP con Apache/mod_php existente, virtual host propio, inicio/parada, prueba PHP, logs y plan revisable de resolución .test.
- Explorador por bases y esquemas (incluidos vacíos), búsqueda de tablas, resumen y operaciones de base con confirmación por nombre.
- Perfiles de conexión persistentes sin contraseña; desconectar conserva el perfil y eliminar conexión lo borra.
- Selector de motor navegable con disponibilidad explícita, alias «local host» y formulario de registros sin checkboxes con Valor/NULL/Predeterminado.
- Árbol plegable, eliminación explícita de conexiones y menús de tablas/registros con teclado y clic derecho.
- Barra Insertar/Importar/Exportar/Operaciones y acciones de datos con selección, texto y doble clic.
- CSV completo, vista previa de importación, COPY atómico y operaciones PostgreSQL de renombrado/vaciado/eliminación.
- Administrador PostgreSQL: conexiones locales, explorador, CRUD visual con concurrencia, estructura y editor SQL.
- Resultados múltiples, cancelación por operación y transacciones separadas del editor visual.
- Perfiles Rust compactos y comando `clean:build` para reducir el uso de disco.
- Inicio muestra solo instalaciones confirmadas, aunque sus servicios no estén activos; estado vacío si no hay ninguna.
- Interfaz centrada en funciones: se retiran eslóganes, subtítulos decorativos y etiquetas de fase.
- Ayuda contextual en navegación, búsqueda, acciones y detalles de diagnóstico, con mouse y teclado.
- Tooltips con cierre mediante Escape, una sola ayuda visible y ajuste a la ventana.

## 0.1.0-alpha.1 — 2026-11-28
- Fundaciones Tauri 2/Rust y React/TypeScript.
- Diagnóstico local de ejecutables y puertos; sin control de procesos externos.
- Interfaz minimalista oscura con marca suministrada por el proyecto.
- Pruebas frontend/Rust, smoke web, CI macOS/Linux y smoke nativo Linux.
- Preparación de instaladores en borradores de release, con SHA-256.
- Documentación de producto, arquitectura, instalación, contribuciones y gobernanza.

El alcance real y la evidencia están en docs/VALIDATION.md; esta entrada no
certifica por sí sola que un workflow o una instalación hayan pasado.

### Validación de instalaciones existentes
- Raíz del proyecto consolidada; metadatos ocultos de Git/CI restaurados.
- Licencia MIT confirmada; revisión inicial a cargo de @Sramirei.
- Detección de XAMPP, PostgreSQL del instalador/Postgres.app, NVM y otros proveedores.
- Versiones reales mediante sondas acotadas; readiness PostgreSQL sin credenciales.
- Proveedor y rutas alternativas en UI, deduplicación de enlaces y contador de runtimes corregido.
