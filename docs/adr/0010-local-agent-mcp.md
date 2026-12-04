# ADR 0010 — Herramientas locales para agentes mediante MCP

- Fecha: 2026-12-02.
- Estado: **Aceptado** por aprobación explícita del diseño el 2026-12-02.
  Implementación M1 en curso; resultados reales en VALIDATION.md.

## Contexto

Kubo tiene diagnóstico, dominios con Apache propio y administradores nativos de
bases. El usuario quiere conectar sus agentes Claude Code, Codex u otros para
operar sobre recursos elegidos. Debe conservarse la arquitectura local-first,
el almacén seguro y la ausencia de control implícito de procesos/archivos ajenos.

## Propuesta

Exponer un servidor MCP stdio desde un modo temprano del ejecutable Kubo. Ese
proceso conecta mediante un canal Unix privado/autenticado con la GUI abierta.
La GUI posee sesiones y concesiones por cliente; cada petición comprueba alcance
y revocación. No abrir un listener HTTP ni reconectar perfiles desde el puente.

M1 ofrece diagnóstico, metadatos de recursos seleccionados y propuestas SQL sin
ejecución. Acciones de escritura y datos de prueba tienen una entrega posterior
con revisión y aprobación reales. Los agentes mantienen autenticación/costes propios.

## Alternativas consideradas

- Chat/API de modelos dentro de Kubo: añade orquestación y cuentas por proveedor.
- Agente embebido: más integración por proveedor antes de aportar interoperabilidad.
- MCP HTTP directo: necesitaría superficie de autorización/red adicional sin ser
  necesario para los clientes locales iniciales; no es el transporte propuesto.

## Consecuencias

Nuevo límite de autorización independiente del IPC frontend; requiere pruebas de
revocación, clientes aislados, cierre, secretos y recursos obsoletos. Evaluar SDK
Rust oficial, fijar versiones y explicar nuevas dependencias antes de incorporarlas.
Windows necesita un transporte/ciclo de vida propio; stdio no prueba ese soporte.
Un agente puede enviar contexto a su proveedor: Kubo debe informar qué se comparte.

## Referencias

- [Diseño MCP](../superpowers/specs/2026-12-02-kubo-mcp-design.md).
- [Entregas para salida pública](../PUBLIC_READINESS.md).
- [Especificación MCP stdio](https://modelcontextprotocol.io/specification/2026-07-28/basic/transports/stdio).
