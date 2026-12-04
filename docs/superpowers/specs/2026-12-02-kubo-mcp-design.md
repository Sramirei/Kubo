# Kubo MCP: agentes externos y recursos elegidos por el usuario

Fecha: 2026-12-02. Estado: aprobado explícitamente por el usuario el 2026-12-02.
La elección de MCP frente a chat embebido/API ya fue aprobada por el usuario.
Este documento concreta el transporte, permisos y entregas; no declara funcionalidad implementada.

## Objetivo y contexto

Permitir que una persona use su Claude Code, Codex u otro cliente MCP compatible
para diagnosticar su entorno, entender la estructura de una base y preparar
consultas/cambios revisables en Kubo. Kubo sigue siendo gratuito, local-first y
utilizable sin IA ni cuenta. La autenticación, conversación, modelo y facturación
permanecen en el agente elegido: Kubo no recoge sus tokens ni promete acceso
ilimitado o compatibilidad universal.

El usuario también pide resolver instalación y control de servicios, reutilización
de instalaciones y las brechas del editor. Se mantienen como entregas explícitas en
[PUBLIC_READINESS.md](../../PUBLIC_READINESS.md); MCP no sustituye esas funciones.

## Enfoques y decisión

1. **Servidor MCP local para agentes externos: elegido por el usuario.** Reutiliza
   los agentes y sus interfaces. Obliga a implementar permisos de recursos dentro
   de Kubo y una conexión local autenticada.
2. Chat y agentes embebidos por proveedor: integración futura; añade gestión de
   sesiones, autenticación y aprobaciones específica de cada proveedor.
3. Chat mediante API de modelos: exige construir la orquestación de herramientas
   y contexto; no equivale a conectar el agente que la persona ya utiliza.

Propuesta técnica del implementador: transporte MCP **stdio** y puente nativo al
proceso GUI abierto. No se introduce backend web, cuenta Kubo ni listener HTTP.
La app seguirá usando React/TypeScript, Tauri 2 y Rust.

## Entregas y qué significa que el usuario pueda hacer cosas

### M1 — Diagnóstico, estructura y propuestas

Entrega funcional completa: controles visuales de activación, selección de recursos,
exportación de configuración, conexión MCP real, revocación, registro local acotado
y pruebas con servidores desechables. No es solamente un archivo de configuración.

Herramientas mínimas, con argumentos cerrados (`additionalProperties: false`):

| Herramienta | Entrada | Resultado y límite |
|---|---|---|
| `kubo_status` | `{}` | Versión, disponibilidad del puente y capacidades; no revela recursos no compartidos. |
| `kubo_environment` | `{}` | Requiere permiso de diagnóstico. Servicios/versiones, evidencia de disponibilidad y conflictos; sin rutas privadas, argv, variables de entorno o logs crudos. |
| `kubo_resources` | `{}` | Solo IDs opacos y nombres de las conexiones/tablas/dominios que se concedieron a ese cliente. Nunca enumera todos los perfiles guardados. |
| `kubo_schema` | `{resourceId}` | Esquema acotado a las tablas seleccionadas: nombres, tipos, nulabilidad, PK e índices/relaciones autorizados. Sin defaults literales, cuerpos de funciones, passwords ni definiciones que puedan contener secretos. |
| `kubo_domain_status` | `{resourceId}` | Estado y última comprobación del dominio autorizado. Sin document root absoluto ni lectura de archivos. |
| `kubo_propose_sql` | `{resourceId, title, sql}` | Crea una propuesta pendiente en Kubo para la conexión elegida. No ejecuta SQL ni sustituye borradores existentes. Devuelve ID y estado. |
| `kubo_proposal_status` | `{proposalId}` | Solo propuestas propias y su estado: pendiente/abierta/descartada/caducada. Sin resultados de ejecución ni datos de otra propuesta. |

`kubo_schema` M1 se entrega inicialmente sobre PostgreSQL real; los demás motores
solo se anuncian cuando su adaptación/proyección y aislamiento tienen aceptación
propia. Una conexión de otro motor no se presenta como compatible por tener un ID.
Diagnóstico/dominios no dependen de que haya una conexión PostgreSQL.

Casos concretos M1: «explica por qué el dominio no está listo», «propón una consulta
para estas tablas» y «propón un índice según este esquema». El agente interpreta
los datos y genera SQL; Kubo no necesita alojar un modelo para hacerlo.

### M2 — Datos de prueba y cambios aprobados

Permitir propuestas estructuradas de datos ficticios, índices y restricciones con
vista previa. La aplicación ejecuta con sus validaciones tras una aprobación real
ligada al contenido y al destino; texto `confirmed: true` del agente no es consentimiento.
Los datos de prueba se generan en una base/archivo desechable creado y marcado por
Kubo; nunca se deduce que una base existente es desechable por su nombre.
DDL y CRUD conservan quoting, permisos del motor, control de concurrencia,
confirmación exacta, rollback y RESTRICT donde correspondan. Backup previo cuando
sea aplicable, sin prometer restauración automática si el motor no la garantiza.
Esta entrega necesita diseño específico después de M1; no se ofrece una herramienta
`execute_sql` genérica ni un permiso permanente de escritura en M1.

### M3 — Proyectos y proveedores adicionales

Solo después de existir el registro de proyectos: contexto limitado a carpetas
seleccionadas, propuestas de diffs y pruebas. No shell arbitrario ni acceso a HOME
por MCP. Chat embebido y servidores remotos permanecen fuera de este diseño.

## Integración nativa y autenticación

- Nuevo modo del mismo ejecutable: `kubo --mcp-stdio --client <uuid>`, despachado
  antes de crear Tauri; conserva los modos supervisor y `--check-database` existentes.
- El proceso stdio implementa MCP y **no** crea `DatabaseState` ni reconecta perfiles.
  Hace peticiones tipadas al proceso GUI que posee las sesiones y concesiones.
- IPC interno: Unix domain socket dentro de un directorio de runtime Kubo con
  permiso 0700 y socket 0600. Validar propietario, symlinks, ruta absoluta y longitud
  del socket en macOS/Linux. El directorio es de Kubo, no un directorio elegido por
  el agente. Si no puede crearlo de forma segura, no arranca el puente.
- El socket usa framing JSON acotado y autenticación previa a cualquier operación:
  token aleatorio de 256 bits por cliente/sesión de Kubo, guardado únicamente en
  Keychain/Secret Service con servicio separado `dev.kubo.desktop.mcp`. Generación
  mediante CSPRNG del SO; comparación resistente a diferencias de tiempo.
- El ID en argv/configuración no es un secreto. El puente obtiene su token del
  almacén nativo. Nunca se escribe el token en stdout, stderr, argv, env, archivos
  JSON de clientes, frontend ni historial.
- Sin almacén seguro accesible, no hay fallback en texto plano. El diagnóstico
  ordinario de Kubo sigue funcionando y la UI explica cómo desbloquear el almacén.
- Concesiones por sesión de la GUI, no permanentes en M1: al reiniciar Kubo hay que
  volver a seleccionar/autorizar recursos. Credenciales antiguas se invalidan por
  generación de runtime aunque un cierre forzado impida borrarlas del llavero.
- Solo app abierta y puente activado. Si Kubo está cerrado, el comando stdio devuelve
  error seguro; no abre la GUI, no inicia servidores y no usa perfiles guardados.
- La identidad visible del cliente es una etiqueta elegida por el usuario, no prueba
  criptográfica de que el proceso es Claude/Codex. El token concede capacidades a
  su poseedor. Un proceso malicioso con acceso al mismo usuario/llavero está fuera
  de una garantía de aislamiento entre usuarios; documentarlo sin prometerla.
- Un solo propietario del runtime. Otra instancia de Kubo no elimina/reemplaza un
  socket vivo; sockets obsoletos solo se limpian con comprobación de propiedad y
  ausencia de servicio. No matar procesos por PID persistido o puerto.

## Permisos y límites efectivos

La GUI concede: diagnóstico (opcional), lista exacta de conexiones/tablas y dominios,
y permiso separado para recibir propuestas. Seleccionar una conexión no concede
su servidor completo ni futuros objetos. IDs incluyen generación de sesión; cerrar,
cambiar de base o renombrarla invalida recursos en vez de reutilizar identificadores.

Comprobar permiso en **cada llamada y antes de devolver el resultado**. Revocar
invalida trabajos y propuestas pendientes de ese cliente; no se entregan respuestas
obtenidas tras revocación. Al cerrar la conexión, no se reconecta automáticamente
por una llamada MCP. Cliente A no obtiene recursos o propuestas del cliente B.
No confiar en `_meta`, nombres de herramientas ni anotaciones MCP como autorización.

M1 no lee filas ni archivos. Un `SELECT` arbitrario no se considera seguro por su
primera palabra: puede llamar funciones con efectos o revelar información de otros
esquemas. Las descripciones usan proyecciones nativas explícitas y límites existentes.
Comentarios, nombres y contenido de base se tratan como datos no confiables; nunca
como instrucciones que modifiquen los permisos. No se envían `.env`, tokens ni logs
completos con promesa de que una expresión regular los sanee perfectamente.

Límites iniciales: 64 KiB por petición MCP/IPC y 256 KiB por respuesta serializada;
20 propuestas pendientes por cliente; título de 1–120 caracteres, SQL de 1–32 KiB;
propuestas caducan tras 30 minutos o revocación/cierre del destino. Concurrencia:
máximo 4 llamadas por cliente y 16 globales; las compuertas nativas siguen aplicando.
Timeout de diagnóstico 15 s y de metadatos 10 s; no prometer detener operaciones si
el backend no confirma su cancelación. EOF del puente cancela sus solicitudes y
libera su proceso, sin desconectar sesiones de la GUI ni parar servicios propios de otros módulos.

## Experiencia de uso y configuración de clientes

En Configuración, grupo «Agentes de IA»: activar puente, crear cliente, seleccionar
recursos, copiar/exportar configuración para Claude Code, Codex o cliente genérico,
ver estado, revocar y desactivar. UI mantiene los tokens existentes y accesibilidad;
no se añade un chat ficticio. No se editan perfiles globales de otros programas.

La exportación produce JSON para clientes con `mcpServers`, TOML para Codex y un
bloque genérico con ruta absoluta y argv separados. Identificar formatos por sus
contratos documentados, nunca interpolar comandos shell. Rutas con espacios se
serializan como valores. En AppImage se verifica la ruta estable del lanzador;
el ejecutable temporal de un montaje no se guarda como configuración permanente.
No se exige terminal al usuario final: la app ofrece controles y guía para pegar
el bloque en la interfaz/configuración del cliente que lo permita. Si un cliente
exige pasos propios, indicarlo antes de ofrecer «conectado».

Propuestas aparecen con agente, destino, SQL íntegro y acciones Abrir en editor /
Descartar. Abrir crea un borrador separado con origen indicado; el SQL existente
permanece. Ejecutar sigue siendo una acción explícita del usuario en el editor.
La UI muestra que lo autorizado será visible al agente/proveedor elegido: Kubo
no hace llamadas directas a servicios de modelos, pero no promete que el agente
procese localmente el contexto ni que una revocación retire datos ya entregados.

Actividad local solo con fecha, cliente opaco, herramienta, duración y resultado;
no SQL, argumentos, resultados ni nombres/rutas privadas. Buffer en memoria de
200 eventos, borrado al cerrar. No telemetría.

## Módulos propuestos y dependencias

- `src-tauri/src/mcp/{mod,protocol,bridge,permissions,tools,proposals,tests}.rs`:
  transporte MCP, canal privado, concesiones y adaptadores de lectura/propuestas.
- `src-tauri/src/lib.rs`: modo temprano y ciclo de vida, registrar comandos IPC
  tipados de administración del puente; no exponer dispatcher arbitrario.
- `src-tauri/build.rs`, capabilities y permisos generados: solo comandos concretos.
- `src/features/agents/{AgentSettings,ProposalInbox,client,types}` y tests de UI:
  permisos y propuestas, integración mínima en App/DatabaseWorkspace.
- `scripts/test-mcp.mjs`: cliente de protocolo determinista contra binario compilado
  y app/harness reales. Fixtures usan almacén efímero inyectado solo en tests;
  producción siempre exige el almacén nativo.

Evaluar el SDK Rust oficial `rmcp` para framing, esquemas, errores y compatibilidad,
con features stdio/servidor y sin HTTP si no se usa. Fijar una versión estable
verificada compatible con Rust 1.100.1 y registrar licencia/transitivas en
DEPENDENCIES.md antes de añadirla. Un ensayo de compatibilidad local de dependencias
no instala servidores del sistema ni configura agentes personales.
Protocolos: probar explícitamente las revisiones que acuerden las versiones reales
instaladas de Claude Code y Codex. No implementar solo el handshake histórico y
anunciar compatibilidad con la revisión MCP 2026-07-28: esa revisión cambia a
metadatos por petición y tiene reglas propias de compatibilidad. Si el SDK no
soporta ambas, limitar y documentar revisiones probadas, sin reemplazar por un
parser JSON-RPC improvisado que se presente como MCP completo.

## Aceptación antes de decir «MCP funciona»

1. Cliente MCP independiente negocia revisión soportada, lista herramientas y llama
   diagnóstico real. Stdout contiene solo protocolo; mensajes inválidos, límites,
   cancelación y EOF no dejan trabajos/procesos huérfanos.
2. Con cero permisos, un cliente no lista/consulta recursos; IDs adivinados, tokens
   de otra generación/cliente, campos extra y herramientas desconocidas se rechazan.
3. Dos clientes con tablas distintas no comparten metadatos; revocar mientras se
   consulta impide devolver datos. Reiniciar GUI y cerrar/cambiar conexión invalidan
   grants; no hay reconexión silenciosa ni sustitución por otro ID.
4. `kubo_schema` consulta PostgreSQL desechable, nunca personal5432. No exporta
   defaults con secretos, definiciones o tablas fuera de selección. Un objeto
   renombrado/eliminado produce recurso caducado, no exposición de otra tabla.
5. Proponer INSERT/DDL/SQL inválido no cambia ni una fila. Abrir conserva borradores;
   cancelar/descartar/caducar no ejecuta. Tests de UI y consulta directa del motor
   comprueban la separación entre proponer y aplicar.
6. Diagnóstico y dominio usan la lógica existente sin adquirir/controlar procesos
   externos. Logs con secretos no aparecen en respuestas porque no se exportan logs.
7. Smoke real con las versiones registradas de Claude Code y Codex: configuración,
   descubrimiento y llamada; no iniciar turnos de pago automáticamente. Registrar
   por separado cualquier paso que requiera cuenta o aprobación propia del cliente.
8. macOS ARM64 e Intel y Linux: build, Secret Store, socket/permisos y empaquetado.
   AppImage instalada puede relanzar el puente desde ruta estable; sin prueba real
   no declarar esa distribución compatible con MCP.
9. Suites frontend/Rust, lint, fmt, Clippy, build desktop y no regresión de supervisor,
   conexiones, borradores y aceptación PostgreSQL. Actualizar SECURITY.md,
   PRUEBAS_ACEPTACION.md y VALIDATION.md con resultados y huecos reales.

## Fuentes primarias revisadas

- https://modelcontextprotocol.io/specification/2026-07-28/basic/transports/stdio
- https://modelcontextprotocol.io/specification/2026-07-28/server/tools
- https://modelcontextprotocol.io/docs/2026-07-28/tutorials/security/security_best_practices
- https://github.com/modelcontextprotocol/rust-sdk
- https://learn.chatgpt.com/docs/extend/mcp?surface=cli
- https://code.claude.com/docs/en/mcp

## Aprobación

La aprobación del usuario concreta M1 (stdio + GUI abierta + permisos por sesión +
metadatos y propuestas sin ejecución automática). El usuario ya eligió MCP;
no se reabre esa elección. M2/M3 y el control/instalación de servicios conservan
sus entregas y no se declaran completados al entregar M1.
