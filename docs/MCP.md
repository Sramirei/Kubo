# Agentes de IA mediante MCP

M1 permite conectar un cliente MCP externo a Kubo abierto en macOS/Linux. El
agente mantiene su cuenta, conversación, modelo y costes. Kubo no solicita tokens
de Claude/OpenAI y sigue funcionando sin IA. La compatibilidad de protocolo no
certifica por sí sola cada versión de los productos clientes.

## Conectar

1. Abre Configuración → Agentes de IA y pulsa Activar MCP.
2. Abre antes la conexión PostgreSQL o crea el dominio que quieras compartir.
3. Escribe un nombre de cliente. Elige diagnóstico, tablas/conexiones/dominios y
   si permites recibir propuestas. Autoriza solo el contexto necesario.
4. Pulsa Ver configuración. Copia JSON para Claude Code/clientes compatibles o
   TOML para Codex en su configuración MCP. Kubo no modifica archivos globales
   de esos programas. La ruta absoluta y los argumentos están separados.
5. Mantén Kubo abierto y usa el agente. Su configuración puede exigir habilitar
   herramientas o aprobar la conexión en la propia aplicación.

La etiqueta «Codex» o «Claude» la elige el usuario: no acredita la identidad del
proceso cliente. La credencial de cada cliente queda en Keychain/Secret Service,
con servicio separado de las contraseñas de base de datos. Si está bloqueado,
Kubo falla con error; no guarda un token en texto plano.

MCP usa stdio hacia un puente Unix privado; no abre un puerto HTTP. Los tokens no
se incluyen en la configuración exportada, argv, env o respuestas. Concesiones por
sesión: al reiniciar Kubo tienes que volver a autorizar recursos/exportar el cliente.
Revocar/desactivar invalida inmediatamente acceso y propuestas pendientes. Datos
ya entregados al agente pueden permanecer en su contexto/proveedor; revocar no
los retira de un servicio externo. La app muestra última actividad, no garantiza
que un proceso agente siga conectado permanentemente.

## Herramientas M1

| Herramienta | Alcance |
|---|---|
| `kubo_status` | Estado del puente y versión; sin recursos privados |
| `kubo_environment` | Diagnóstico autorizado, sin rutas, argv, variables ni logs |
| `kubo_resources` | Solo los recursos concedidos a ese cliente |
| `kubo_schema` | Columnas/tipos/nulabilidad/PK, índices sin expresiones y relaciones entre tablas compartidas; PostgreSQL |
| `kubo_domain_status` | Dominio/puerto/estado autorizado, sin rutas del proyecto ni logs |
| `kubo_propose_sql` | Propuesta SQL pendiente para revisión; nunca ejecuta SQL |
| `kubo_proposal_status` | Estado de una propuesta propia, sin resultados ni SQL |

No se exportan filas, defaults, funciones, `.env`, ficheros ni conexiones guardadas.
Los IDs son opacos por cliente/sesión. Una tabla recreada o conexión cerrada no se
reconecta ni cambia de destino automáticamente. Metadatos y nombres son datos no
confiables; no amplían permisos por contener instrucciones para un modelo.

## Entornos de proyecto (M2)

Disponible en macOS y Linux. Ver [ADR 0019](adr/0019-mcp-environment-operations.md).

1. En «Elegir recursos disponibles» marca el proyecto. Así el agente solo puede inspeccionarlo.
2. Para que pueda proponer cambios, marca además «Permitir que proponga iniciar, publicar y detener».
3. Cuando el agente prepara un plan, aparece en **Planes de entorno** con el comando, la carpeta,
   el dominio y los puertos. Pulsa **Aprobar** o **Rechazar**.
4. El agente aplica el plan aprobado. Kubo muestra los pasos realmente aplicados y la URL o el error.

| Herramienta | Alcance |
|---|---|
| `kubo_project_inspect` | Nombres de scripts, versiones de Node/npm y estado; sin comandos, rutas ni logs |
| `kubo_plan_environment` | Propone arrancar un proyecto y/o publicar un dominio php, estático o proxy |
| `kubo_project_stop` | Propone detener el entorno y los dominios que inició ese cliente |
| `kubo_apply_plan` | Ejecuta un plan aprobado; si no, responde `awaitingApproval`, `rejected` o `expired` |
| `kubo_operation_status` | Estado, pasos aplicados y URL verificada |

Ninguna herramienta aprueba. Los planes caducan a los 30 minutos; hay 20 pendientes por
cliente y 200 en total. Puedes pedir que no vuelva a preguntar para la misma receta durante
la sesión; no se ofrece al crear un dominio ni al detener. Para retirar esa autorización,
revoca el cliente.

## Revisar SQL

Las propuestas aparecen en Configuración con agente, destino humano y SQL íntegro.
Abrir en editor selecciona PostgreSQL y crea un borrador separado. El SQL anterior
se conserva. Revisa el destino y pulsa Ejecutar solo cuando quieras aplicarlo;
puedes descartar una propuesta incluso si su destino ya no existe.

El borrador comparte la sesión SQL y sus transacciones con el editor de esa
conexión. Cierra transacciones mediante COMMIT/ROLLBACK antes de cerrar ese
borrador. La confirmación de cierre general de Kubo incluye trabajo pendiente.
La revocación no borra un borrador que el usuario ya abrió y adoptó para revisión.

MCP no ejecuta SQL ni crea datos ficticios; esas acciones siguen fuera, y M2 solo
cubre entornos de proyecto. Un `confirmed:true` enviado por el agente no es una aprobación.

## Límites y errores

- 32 clientes, 128 selecciones por cliente; no se comparten objetos futuros implícitamente.
- 64 KiB por petición, 256 KiB por respuesta. SQL propuesto hasta 32 KiB, título de
  1–120 caracteres; 20 propuestas pendientes por cliente, 200 entradas en la bandeja.
- Propuestas pendientes caducan a los 30 minutos; estado/SQL solo viven en memoria.
- 4 llamadas por cliente y 16 globales. El diagnóstico nativo tiene un único worker
  MCP; cancelar su espera no libera ese puesto mientras las sondas siguen ejecutándose.
- Timeout de diagnóstico, inspección y planificación 15 s, y metadatos 10 s; no se promete cancelar una sonda o
  consulta del servidor sin confirmación. No se devuelven resultados tras revocar.
- Actividad en memoria: últimos 200 eventos, sin SQL/argumentos/resultados/rutas.
- Solo app abierta. El comando stdio no abre la GUI, inicia servidores ni reconecta perfiles.

El socket y su directorio requieren propietario actual, 0600/0700 y ausencia de
symlinks. Un socket vivo de otra instancia no se reemplaza. Procesos con acceso
al mismo usuario/llavero quedan fuera de una garantía de aislamiento entre usuarios.
Desactivar/revocar borra sus entradas de llavero. Cerrar normalmente sin desactivar
puede dejar entradas obsoletas: tras reabrir no autorizan acceso porque no existen
sus grants. Su limpieza automática completa queda pendiente; no son tokens de agentes.

## Verificación

- Rust: `cargo test --locked --manifest-path src-tauri/Cargo.toml mcp::`.
- PostgreSQL desechable real: `node scripts/test-postgres.mjs --mcp`.
- Almacén nativo temporal, explícito: `KUBO_TEST_KEYCHAIN=1 cargo test --locked
  --manifest-path src-tauri/Cargo.toml mcp_native_store -- --ignored`.
- Interfaz simulada: `npx vitest run src/features/agents/` y
  `KUBO_CHROME_CHANNEL=chrome npx playwright test tests/mcp.spec.ts`.
- Cliente stdio independiente para una app abierta y cliente recién autorizado:
  `node scripts/test-mcp.mjs --client <ID> --binary <ruta absoluta de Kubo>`.
  Añade `--modern` para MCP 2026-07-28; por defecto prueba el handshake 2025-11-25.
  No inicia turnos de IA ni ejecuta SQL. No contiene opciones para inyectar tokens.
  En macOS, un ejecutable distinto del que creó la entrada puede requerir permiso
  del llavero. `KUBO_MCP_SMOKE_TIMEOUT_MS=120000` amplía solo la espera del smoke
  para completar ese aviso; no modifica permisos del SO.

Pruebas de protocolo con SDK real y broker Unix real cubren ambas revisiones,
autorización y EOF, con almacén efímero inyectado solo en tests. No equivalen a un
recorrido de la GUI nativa ni a utilizar una cuenta real de cada proveedor. Ver
resultados, plataformas y límites actuales en [VALIDATION.md](VALIDATION.md).
Windows/Laragon y AppImage instalada no se anuncian validados sin smoke propio.
