## Actualización — 2026-12-04

B2 implementa primera apertura y catálogo reales para macOS Apple Silicon 15+:
Apache/PHP incluido, MySQL descargable y PostgreSQL opcional. Controla estas instancias
propias sin adoptar XAMPP ni bases existentes. Se verificaron con raíces temporales,
no en una VM limpia. **La salida pública general y la promesa «XAMPP y más» siguen
sin aprobarse**: falta matriz Linux/Intel, MariaDB instalable, firma/notarización,
actualización/desinstalación y resolver los límites anteriores MCP/QA por plataforma.
Tampoco se ofrece pausa arbitraria de bases ni paridad completa con phpMyAdmin.
Los dictámenes anteriores fechados se conservan como historial; ver
[VALIDATION](VALIDATION.md) e [INSTALLATION](INSTALLATION.md).

# Kubo: entregas para resolver las cinco brechas de salida pública

Fecha: 2026-12-02. Estado: alcance de trabajo solicitado, **no funcionalidades completadas**.
Base: revisión de la rama `fixed/column-structure-editor`, requisitos R01–R10,
PRUEBAS_ACEPTACION.md y dictamen de VALIDATION.md. Se preserva el trabajo local.

El usuario pide resolver las cinco brechas y conectar sus agentes mediante MCP.
MCP M1 está implementado con las limitaciones nativas registradas en VALIDATION.md.
B1 añade PostgreSQL y Apache/PHP propios; no cierra ni sustituye las otras entregas.
No se anuncia paridad de XAMPP/phpMyAdmin por tener más motores o herramientas IA.

## Estado al 2026-12-03

**Todavía no listo para anunciar «lo mismo que XAMPP y más».** B1 permite preparar,
iniciar/detener/reiniciar individualmente y por grupo PostgreSQL y Apache/PHP propios,
con salud de arranque, logs, confirmación y persistencia. Reutiliza binarios existentes;
no instala el stack ni controla procesos de otras aplicaciones. Quedan MySQL/MariaDB,
pausa segura, catálogo/instalación limpia, matriz de plataformas y demás criterios de
publicación. La interfaz del editor mantiene sus diferencias por motor y no se declara
paridad completa con phpMyAdmin. Evidencia y límites en [SERVICES](SERVICES.md) y
[VALIDATION](VALIDATION.md).

## Orden de entregas con resultado utilizable

| Entrega | Qué recibe la persona | Cierre verificable |
|---|---|---|
| A. MCP M1 | Conectar Claude Code/Codex/cliente compatible, elegir recursos, diagnosticar y recibir propuestas SQL | Diseño de MCP y aceptación nativa/protocolo/GUI; ningún SQL ejecutado por el agente en M1 |
| B. Servicios gestionados | Iniciar/detener/reiniciar Apache/PHP, MariaDB, MySQL y PostgreSQL desde UI, con logs y salud | Cada adaptador inicia una instancia propia, prueba de estado real y cierre/reinicio seguro, listener externo intacto |
| C. Catálogo y asistente | En equipo limpio, instalar el stack seleccionado y verificarlo sin terminal | Paquetes verificables por plataforma, consentimiento, cancelación, rollback y pruebas de instalación limpia |
| D. Instalaciones y conexiones existentes | Encontrar proveedores, elegir reutilización y abrir sus bases con credenciales propias | Matriz de proveedores/versiones/SO real, permisos y salud; sin copiar datos ni descubrir contraseñas |
| E. Editor de bases completo según motor | Flujos comunes familiares, administración, SQL y respaldos consistentes | Matriz por motor + aceptación nativa de cada capacidad, no solo interfaz simulada |
| F. M2/M3 IA y publicación | Cambios aprobados/datos de prueba; luego proyectos; instaladores públicos probados | Aprobaciones no falsificables, entornos desechables, pruebas por plataforma y release revisado |

B/C/D pueden compartir infraestructura, pero se aceptan por separado. Si falla
una fuente de descargas, B/D siguen siendo útiles con binarios existentes.
Cada entrega tendrá su diseño y plan de implementación, evitando mezclar un
refactor masivo con el cierre de una brecha.

## 1. Inicio, parada, reinicio y pausa

- Extraer/adaptar el supervisor de procesos propios ya utilizado por dominios,
  sin adoptar PID persistidos, matar por puerto ni modificar XAMPP/PostgreSQL ajenos.
- Registro persistente de instancias **creadas por Kubo**: motor/versión, proveedor,
  rutas de config/datos propias, puerto loopback, logs acotados y política de cierre.
  Nunca inferir propiedad porque el puerto responde o existe un archivo PID.
- Cada motor proporciona inicialización de datos, configuración, readiness, parada
  ordenada, timeout y recuperación. La UI distingue detectado, externo disponible,
  propio iniciando/activo/deteniendo/detenido/error. Un puerto abierto no es salud.
- Iniciar/detener todo solo afecta al conjunto gestionado y muestra resultados por
  instancia; no presenta éxito total si una falla. Reiniciar exige confirmar parada
  antes de volver a iniciar y conserva datos.
- Servicios externos pueden abrirse/diagnosticarse; administrarlos exige un adaptador
  de proveedor y una autorización específica. No se incorporará un `sudo` genérico.
- **Pausa no se declara resuelta como sinónimo engañoso de detener.** Antes de ofrecer
  Pausar/Reanudar se definirá y probará por motor qué ocurre con conexiones activas
  y escrituras. SIGSTOP indiscriminado en servidores de base de datos no es el diseño.
  La entrega inicial cubre iniciar/parar/reiniciar y conserva explícita esta decisión
  pendiente si el proveedor no ofrece una pausa segura.

Aceptación: puerto ocupado ajeno, credenciales de instancia propia, fallo de readiness,
espacio insuficiente, SIGKILL del padre, trabajadores activos, parada durante consulta,
reapertura de app y preservación de archivos/servicios externos. E2E nativo desde UI
con datos desechables y sin comandos del usuario. Logs y errores accionables.

## 2. Instalación de Apache/PHP/MySQL/MariaDB/PostgreSQL

Instalación en directorios de usuario gestionados por Kubo como objetivo; Apache
necesita PHP compatible para cumplir el flujo PHP. MySQL y MariaDB son opciones
separadas del catálogo: no se hacen pasar una por otra ni comparten datadir.
El asistente puede ofrecer Apache+PHP+MariaDB y PostgreSQL opcional; el catálogo
conserva la posibilidad de elegir MySQL y distintas instancias/puertos.

No inventar URLs/hashes ni ejecutar shell remoto. Diseñar manifiestos versionados
que definan: motor/versión, SO/arquitectura, origen, tamaño, SHA-256 del artefacto,
licencias/avisos/fuentes, formato permitido y dependencias. Un manifiesto firmado
con clave confiada por la app autentica ese catálogo; un hash descargado del mismo
origen sin una raíz de confianza no se presenta como verificación de autoría.

Propuesta de suministro a diseñar antes de publicar el catálogo: paquetes mantenidos
por Kubo en CI desde fuentes oficiales verificadas o redistribuibles de proveedor
cuya licencia se haya revisado. La elección de cada paquete se prueba antes de
marcarlo instalable: no ofrecer una tarjeta activa apoyada en un placeholder.
La redistribución de cada componente y sus obligaciones se revisan por separado;
no se presupone que MIT de Kubo cambia las licencias de los servidores.

- Descarga temporal, progreso real, validación previa, extracción que rechaza traversal,
  enlaces fuera del destino y expansión excesiva; publicación atómica del componente.
- Cancelación/fallo limpia solo su staging. Actualizar conserva datos y exige backup
  y compatibilidad; no migra datadirs mayores por inferencia.
- Dependencias del SO, Rosetta, package managers y hosts requieren consentimiento
  explícito cuando procedan. El instalador de la app no ejecuta esos cambios ocultos.
- Desinstalar un componente propio no elimina datos/proyectos por defecto. Presentar
  por separado el borrado de datos y su confirmación exacta.

Aceptación CU-INS: VM/equipo limpio por plataforma, descarga cortada, offline,
checksum/firma incorrectos, paquete de arquitectura equivocada, extracción maliciosa,
cancelación y rollback; después readiness y conexión/consulta reales desde Kubo.
No usar el equipo ni bases personales como prueba de instalación o migración.

## 3. Reutilización y bases existentes

Mantener descubrimiento de XAMPP, PostgreSQL del instalador, Postgres.app y rutas
existentes; añadir fuentes solo con fixtures y pruebas de proveedor real. El usuario
puede elegir ruta mediante selector nativo cuando no se encuentre automáticamente.
Un candidato detectado no es una sesión autenticada: el asistente explica host,
puerto y usuario, y pide las credenciales que falten sin leerlas de `.env`, proyectos
o configuraciones ajenas. Keychain/Secret Service es opcional y explícito.

Separar tres acciones: «abrir/conectar» a servicio ya activo; «usar binarios» para una
instancia nueva de Kubo; «gestionar servicio externo» solo si existe soporte específico
y consentimiento. No mezclar sus estados ni afirmar que gestionar una copia propia
controla la instalación original. No copiar bases para abrirlas por protocolo.

Laragon/Windows requiere un trabajo de plataforma independiente: descubrimiento,
procesos/Job Objects, almacén seguro, transporte MCP local, directorios/configuración,
instaladores y pruebas Windows. macOS/Linux siguen siendo primeros según AGENTS.md;
la brecha de Laragon se mantiene abierta hasta que esa matriz se ejecute. No usar
éxito con MariaDB de XAMPP macOS como evidencia de Laragon o MySQL de Oracle.

Aceptación: conexión correcta/incorrecta, permisos insuficientes, puerto ocupado por
otro proceso, reconexión, olvidar secretos, rutas con espacios y versiones múltiples.
Pruebas desechables representativas de cada proveedor, sin detener ni migrar servicios ajenos.

## 4. Editor comparable a phpMyAdmin

Mantener UI propia de Kubo y flujos familiares: árbol de objetos, datos, estructura,
SQL, importar/exportar, restricciones, usuarios/privilegios y respaldos. No clonar
visualmente phpMyAdmin ni asumir que capacidades PostgreSQL existen en MySQL/MariaDB.

Primero auditar y cerrar CU-R07-01..19 por motor con resultados nativos. Los cinco
criterios PostgreSQL de la última tanda tienen cobertura; no se reabren ni se
presentan como cobertura de otros motores. Incluir catálogos grandes, claves
naturales, tablas sin PK, concurrencia, sesiones/transacciones, vistas, precisión,
CSV legible, backups verificados y permisos. Igualar controles comunes donde la
capacidad existe y explicar diferencias que decide el motor.

Completar la matriz PHPMYADMIN_PARITY.md para **cada motor**, señalando las tareas
concretas pendientes: diseñadores de consultas/relaciones donde falten, búsqueda
entre objetos/datos, formularios de objetos programables/privilegios, formatos
adicionales y seguimiento de estructura si se exige esa equivalencia. Definir y
aceptar cada función antes de afirmar paridad completa. MongoDB usa equivalentes
BSON/documentales; no recibe un editor SQL ficticio.

## 5. Criterio para anunciar «XAMPP y más»

El anuncio debe poder demostrarse en una instalación limpia mediante un recorrido
sin terminal: instalar el stack, iniciar/parar/reiniciar servicios propios, publicar
un proyecto PHP, crear/conectar una base, editar/consultar/exportar/restaurar datos y
usar un agente conectado con recursos explícitos. Informar las diferencias por SO.

Condiciones de publicación: versión nueva, cambios locales integrados/revisados,
CI macOS ARM64/Intel y Linux, matriz real de motores/proveedores, pruebas de
instalación/desinstalación/actualización, documentación de seguridad actualizada,
licencias/avisos y política de firma/notarización. Windows/Laragon o pausa no se
anuncian antes de cumplir su aceptación. La app debe seguir funcionando sin IA.

Este documento registra el trabajo requerido. Las casillas de requisitos solo se
cierran con resultados reales en VALIDATION.md. No se modifican las ocho marcas
`test.fail` de producto para maquillar la disponibilidad.

## Primera entrega aprobada: MCP M1

[MCP M1: diseño concreto](superpowers/specs/2026-12-02-kubo-mcp-design.md).
[ADR 0010 propuesto](adr/0010-local-agent-mcp.md).
El usuario aprobó explícitamente el diseño el 2026-12-02. El plan ejecutable está
en `superpowers/plans/2026-12-02-kubo-mcp-m1.md`; la implementación y validación se
registran en MCP.md/VALIDATION.md. B–F conservan su trabajo pendiente.
