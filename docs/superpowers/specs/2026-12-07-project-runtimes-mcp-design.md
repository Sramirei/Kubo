# Proyectos ejecutables y MCP operativo

Estado: propuesta concreta para las siguientes entregas; no implementada.
Orden solicitado el 7 de diciembre de 2026: publicación, dominios existentes,
proyectos/runtimes y MCP. Esta propuesta desarrolla los dos últimos puntos;
no cambia los límites de la candidata 0.3.0-alpha.2.

## Objetivo

Que una persona o su agente autorizado pueda preparar un proyecto local, arrancar
su entorno, obtener una URL verificada y detener únicamente lo que Kubo inició.
Ejemplo objetivo: «crea tienda.localhost para este proyecto React y arráncalo».
Las acciones deben poder realizarse también desde la interfaz, sin IA.

## Estado de partida

- `projects.rs` guarda referencias y un comando como texto; no lo ejecuta.
- Servicios y dominios ya tienen supervisores de procesos propios, grupos y
  una tubería que permite detenerlos si muere Kubo.
- Dominios publica PHP mediante Apache/mod_php o el PHP-FPM propio. No existe
  un proveedor estático puro ni proxy de un servidor de desarrollo.
- MCP M1 permite diagnóstico, metadatos PostgreSQL y propuestas SQL; no ejecuta
  operaciones ni comparte archivos, logs o filas.
- El plan HTTPS/80/443 es una entrega separada. No es requisito para comenzar
  con HTTP en loopback y puertos altos.

## Enfoques considerados

1. **Ejecutor general de comandos.** Rápido, pero el campo de texto actual no
   define límites, salud, árbol de procesos ni destino. Se descarta para este corte.
2. **Adaptadores por tipo de proyecto sobre supervisores propios.** Reutiliza
   procesos y permisos de Kubo y permite comprobar cada flujo. Es la propuesta.
3. **Docker obligatorio.** Aislaría algunos entornos, pero contradice el producto
   local sin dependencia obligatoria de Docker; queda fuera.

La elección de adaptadores y el corte inicial Node/Vite son propuestas técnicas,
no decisiones adicionales atribuidas al usuario.

## Entrega P1: gestionar Node/Vite

- Primera plataforma: macOS y Linux. Windows requiere su propio supervisor y
  aceptación con Job Objects antes de habilitar ejecución allí.
- Inspeccionar `package.json` con límite de tamaño y sin ejecutar scripts durante
  la detección. Mostrar scripts disponibles, proveedor Node/npm y requisitos.
- Empezar por Vite identificado y un script elegido explícitamente. No etiquetar
  Next.js, Node genérico o cualquier script `dev` como Vite por su nombre.
- El `startCommand` antiguo continúa como referencia: no se ejecuta ni se
  transforma automáticamente en una receta autorizada.
- Guardar una receta tipada: proyecto, adaptador, proveedor, script, host loopback
  y puerto. Kubo construye argv separados; nunca interpola una línea en shell.
- `npm run` ejecuta código del proyecto: antes del primer arranque, la interfaz
  muestra exactamente la receta y explica ese efecto. La confianza se vincula a
  proyecto/receta y al manifiesto revisado; un cambio exige revisar de nuevo.
- No instalar dependencias, modificar `package.json` ni descargar runtimes al
  pulsar Iniciar. Si faltan Node/npm o dependencias, informar y guiar al usuario.
- Forzar las opciones Vite de loopback, puerto y conflicto estricto mediante su
  adaptador; rechazar una receta que introduzca opciones incompatibles. No ejecutar
  con privilegios ni terminar el proceso ajeno que ocupa un puerto.
- Crear un grupo propio supervisado y una concesión de vida desde Kubo. Al cerrar,
  escalar únicamente ese grupo y verificar su salida. No adoptar un PID guardado.
- La URL no se considera lista solo porque el puerto abra: correlacionar proceso
  propio, destino y respuesta HTTP esperada. Si no puede atribuirse, estado incierto.
- Estados: detenido, iniciando, disponible, deteniendo y error. Logs locales
  acotados en memoria, sin exportarlos a MCP por defecto. Sin autoarranque inicial.
- Interfaz en Proyectos: receta, proveedor, puerto, Iniciar/Detener/Reiniciar,
  Abrir y Logs. Conservar la estética y las referencias actuales.

## Entrega P2: dominios estáticos y proxy

Extender los dominios mediante un tipo versionado, preservando los registros
actuales como PHP por defecto. Registrar ADR antes del cambio del modelo.

| Tipo | Destino | Comprobación |
|---|---|---|
| PHP | Raíz pública y proveedor PHP actual | Sonda PHP existente |
| Estático | Carpeta compilada elegida, por ejemplo `dist/` | Archivo de salud propio; fallback SPA explícito |
| Proxy | Instancia de proyecto gestionada, por su ID | Proceso/destino y sonda a través del proxy |

- Proveedor Apache que no exija PHP para estáticos y proxy. No quitar las
  comprobaciones PHP de los dominios que sí ejecutan PHP.
- Proxy solo hacia `127.0.0.1`/`::1` y puertos altos de una instancia propia.
  No aceptar URL remota ni un upstream arbitrario enviado por el agente.
- Validar Host, WebSocket/HMR, SSE y streaming. Inyectar opciones de Vite para
  aceptar únicamente el dominio revisado, sin `allowedHosts: true` global.
- Solo HTTP/puertos altos al principio. HTTPS y eliminación del puerto en la URL
  se integran después mediante el plan existente y sus permisos del sistema.
- No anunciar SSR/Next/Python hasta añadir y aceptar su adaptador. Cada tecnología
  declara su capacidad real, no un soporte universal por usar un proxy.

## Contratos técnicos del primer corte

Estas decisiones concretan la propuesta sin ampliar sus funciones:

- **Script admitido:** invocación directa de `vite` y opciones reconocidas por el
  adaptador. Rechazar wrappers, cadenas con `&&`/pipes, sustituciones, redirecciones,
  servidores diferentes y hooks `pre<script>`/`post<script>` hasta tener un adaptador
  específico. No deducir un ejecutable seguro solo por existir Vite como dependencia.
  La interfaz explica que npm usa su propia ejecución de scripts; no es un sandbox.
- **Proveedor:** fijar las rutas canonicalizadas de Node/npm y sus versiones en
  la receta revisada; no volver a resolver otro binario por PATH al aplicar el plan.
  Cambios de proveedor, receta, `package.json`, lockfile o configuración Vite
  detectada invalidan la autorización. Esa identidad no garantiza la seguridad
  del código: el proyecto y sus dependencias pueden ejecutar código local.
- **Presupuestos iniciales:** 60s para inicio/verificación HTTP; parada SIGTERM
  hasta 10s y luego SIGKILL con espera de 5s. Un proceso que no puede confirmarse
  cerrado se marca como incierto; no se declara el puerto liberado. URLs con
  disponibilidad incierta no habilitan Abrir como destino verificado.
- **Concurrencia:** una operación de mutación por proyecto y por dominio. Registrar
  operación creadora, recurso previo y consumidores activos. Reutilizar exige
  compatibilidad exacta. La compensación solo detiene un recurso recién creado
  por esa operación y sin otros consumidores; si falla, se informa y queda visible.
- **Reinicio de Kubo:** las recetas permanecen, pero las concesiones de ejecución
  no. Reconciliar el cierre supervisado y estados inciertos; no retomar control
  de un PID/puerto ni arrancar automáticamente un recurso encontrado.
- **HMR:** en P2, el adaptador debe definir cómo suministra Host permitido y host/
  puerto externos del cliente HMR sin editar la configuración original. Si una
  versión/configuración no admite el mecanismo validado, ofrecer solo el modo
  local P1; no afirmar soporte de proxy con HMR por pasar una petición HTTP.

Estas reglas deben registrarse también en un ADR al implementar el modelo de
recetas y tipos de dominio.

## Entrega M2: operar desde agentes

Mantener stdio local, credenciales seguras, revocación y permisos por recurso de
M1. Reutilizar las mismas operaciones de UI y núcleo; no añadir un ejecutor general.

Herramientas propuestas (los nombres no existen todavía):

| Herramienta | Resultado |
|---|---|
| `kubo_project_inspect` | Adaptador, capacidades y requisitos autorizados |
| `kubo_plan_environment` | Plan de servicios/dominio, conflictos y acciones |
| `kubo_apply_plan` | Ejecuta únicamente el plan autorizado vigente |
| `kubo_operation_status` | Progreso y estado real; URL cuando está verificada |
| `kubo_project_stop` | Detiene procesos propios dentro de una concesión vigente |

### Permisos y aprobación

- Compartir un proyecto es independiente de permitir iniciar sus procesos o
  crear sus dominios. Compartir una tabla tampoco permite leer sus filas.
- Planes guardados en el núcleo, con ID opaco por cliente, hash del contenido,
  revisión de receta/manifiesto, destinos y caducidad. No confiar en un plan
  suministrado íntegramente por el agente.
- La aprobación proviene de la UI de Kubo. El agente no puede concederse acceso
  con `confirmed: true`, aprobar un plan ni ampliar su ámbito.
- Se puede autorizar una receta rutinaria por proyecto para no preguntar en cada
  arranque; un manifiesto o receta distinto invalida esa autorización.
- Hosts, confianza de certificados y operaciones destructivas conservan sus
  consentimientos específicos. M2 inicial no restaura bases ni ejecuta SQL libre.
- Revocar impide operaciones nuevas; una operación en marcha se detiene en el
  siguiente punto seguro y comunica qué cambios ya se aplicaron. Los procesos
  ya arrancados quedan visibles en Kubo para control del usuario.
- Aplicar dos veces un plan devuelve la misma operación, incluso mientras está
  en marcha. Antes de cada paso se revalidan permisos, aprobación/caducidad,
  versiones de recursos, receta y conflictos. Un cambio relevante exige un plan
  nuevo, no una mutación silenciosa del que ya se aprobó.
- Auditoría local de cliente, recurso, acción, aprobación y resultado; sin secretos,
  contenidos de archivos, SQL o logs del proyecto. Logs requieren otra concesión.
- Límites de concurrencia, tamaño y tiempo de M1 se mantienen y se amplían solo
  cuando una prueba y un caso concreto lo exijan.

### Fallos parciales

Planificar por pasos y registrar cuáles terminaron. Si el dominio falla después
de arrancar un proceso nuevo, detener solo lo creado por esa operación cuando sea
seguro; conservar recursos que ya existían. Mostrar el estado parcial. No borrar
carpetas del proyecto ni reinicializar una base como recuperación automática.

## Aceptación antes de habilitar

1. Procesos desechables: inicio, conflicto ajeno, salida temprana, parada, cierre
   forzado de Kubo y ausencia de procesos huérfanos. Nunca usar proyectos personales.
2. Vite real: HTTP, puerto ocupado, HMR WebSocket, cambios del manifiesto y reinicio.
3. Apache real: PHP sigue funcionando; SPA y proxy; Host ajeno rechazado; SSE/HMR;
   proceso y archivos externos intactos.
4. MCP con cliente stdio independiente: recurso sin compartir, plan cambiado,
   aprobación caducada, revocación y doble aplicación. Ninguna elevación implícita.
5. UI nativa por plataforma y documentación de capacidades/errores. Fixtures del
   renderer se reportan por separado de estas integraciones.

Incluir hooks y wrappers rechazados, dos planes simultáneos, revocación entre
pasos, reinicio tras compensación incompleta y disponibilidad HTTP con WebSocket
fallido. La revisión de implementación debe comprobar estos contratos expresamente.

## Límites iniciales

Sin instalación automática de dependencias del proyecto, shell arbitrario, agentes
remotos vía Internet, soporte universal de frameworks, Windows operativo ni cambios
en servicios externos. Estas funciones necesitan entregas independientes.
