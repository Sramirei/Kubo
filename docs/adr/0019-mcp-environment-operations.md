# ADR 0019 — Operaciones de entorno por MCP (M2)

Fecha: 2026-12-07. Estado: implementada con interfaz de aprobación; verificada en macOS con recursos desechables y aprobación mediante el método local; la ventana empaquetada con un cliente de IA externo sigue pendiente.

## Contexto

El [diseño aprobado](../superpowers/specs/2026-12-07-project-runtimes-mcp-design.md) permite que un agente arranque un proyecto y lo publique, sin convertir MCP en un ejecutor de comandos ni dejar que el agente se apruebe a sí mismo.

## Decisión

1. Compartir un proyecto (`Selection::Project`) solo permite inspeccionarlo. Operar exige `operate`, concedido aparte.
2. El agente pide qué quiere (script, puerto, nombre y tipo de dominio). No envía rutas, comandos, URL ni confirmaciones. Kubo construye el plan, lo guarda y ejecuta únicamente su copia.
3. Iniciar, publicar y detener se aprueban o rechazan en Kubo (orden local `mcp_plan`). No existe herramienta MCP equivalente.
4. Aplicar dos veces devuelve la misma operación. Dos operaciones en curso no comparten proyecto, nombre ni puerto.
5. Antes de cada paso se revalidan permiso, caducidad, carpeta registrada, receta y estado del dominio.
6. Si falla, se revierte solo lo que creó o inició esa operación. Si se revoca o se cierra Kubo, se detiene en el siguiente punto seguro **sin revertir**: lo aplicado queda visible para que lo controle el usuario.
7. El usuario puede recordar una aprobación para la misma receta. Crear un dominio y detener se aprueban siempre.
8. El agente recibe mensajes de error fijos; el detalle (que puede contener rutas) solo está en la vista local.

## Límites conocidos

- Planes, operaciones y aprobaciones recordadas viven en memoria.
- Un plan de detención aprobado detiene el entorno del proyecto aunque lo haya iniciado el usuario (la pantalla lo avisa). De los dominios solo detiene los que inició ese cliente y siguen con la misma configuración.
- Los planes pendientes solo se ven en Configuración → Agentes de IA; no hay aviso en otras pantallas.
- No instala dependencias, no cambia hosts ni certificados y no ejecuta SQL.
- En Windows las operaciones se rechazan.
