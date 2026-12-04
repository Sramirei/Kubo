# Seguridad

Kubo es una aplicación local de desarrollo. La alpha no debe usarse para operar
entornos de producción. El checkout actual incluye administradores de bases de
datos, dominios Apache propios y herramientas MCP opcionales; los instaladores
anteriores pueden tener un alcance diferente. Ver docs/VALIDATION.md y las notas
de la versión instalada antes de atribuirle capacidades del código fuente.

## Reportar una vulnerabilidad

Usa [Report a vulnerability](https://github.com/Sramirei/Kubo/security/advisories/new)
si el reporte privado está habilitado. Si no aparece, contacta al mantenedor por un
canal privado disponible en su perfil de GitHub. No publiques exploits, credenciales
ni rutas privadas en issues públicos. Incluye versión, plataforma, reproducción
mínima e impacto. No hay SLA ni programa de recompensas comprometido.

## Superficies y límites

- React no ejecuta shell. Los comandos Tauri nativos están enumerados y limitados
  a la ventana principal local; no hay un dispatcher libre de comandos. La CSP
  restringe scripts, frames y conexiones del renderer. El código nativo tiene
  permisos efectivos del usuario del SO; CSP no es una sandbox para los drivers.
- Detección: rutas/binarios validados, argv separados, versiones y salud con
  timeouts/salida acotada. Un puerto abierto no establece identidad o propiedad.
- Bases: conexiones SQL/documentales de loopback y archivos SQLite elegidos. Las
  contraseñas de conexión quedan en Rust; guardarlas es opcional mediante Keychain
  o Secret Service, sin fallback persistente en texto plano. El editor SQL puede
  modificar datos con los permisos del usuario de base; no es solo lectura.
- Operaciones visuales usan validación/quoting/parámetros y confirmaciones según
  su contrato. El motor decide permisos y restricciones. DDL arbitrario, SQL de
  funciones o un backup de origen no confiable pueden tener efectos: revisar antes
  de ejecutar/restaurar. No hay una garantía de rollback universal entre motores.
- Dominios: configuración/datos propios y listener loopback; reutiliza binarios
  existentes, sin adoptar servicios ajenos. El supervisor retiene propiedad de
  procesos propios y su grupo; no mata un listener por puerto ni un PID recuperado.
  No se modifica hosts ni se ejecutan instalaciones/privilegios implícitamente.
- Archivos/backups: rutas mediante selectores nativos, publicación atómica donde
  el adaptador lo soporta y restauración en destino nuevo según la guía del motor.
  Los formatos y límites difieren por motor; consultar docs/DATABASES.md.

## MCP M1

MCP se activa explícitamente en Configuración. El cliente externo lanza el mismo
binario en modo stdio, que conecta a la GUI abierta mediante un socket Unix privado
0700/0600, propietario actual y sin symlinks. No hay listener HTTP MCP. Cada cliente
usa una credencial aleatoria distinta en el almacén del SO, separada de contraseñas
de bases; no se exporta al renderer, argv, env, configuración JSON/TOML ni historial.
La etiqueta del cliente no acredita qué producto/proceso usa la credencial.

Los grants son por sesión y lista explícita de recursos; se verifican en cada
llamada y antes de devolver resultados. No reconecta perfiles, lee archivos ni
filas, exporta defaults/definiciones/logs, ejecuta SQL o inicia/detiene servicios.
Solo ofrece diagnóstico saneado, estructura PostgreSQL seleccionada, estado de
dominio y propuestas SQL que el usuario debe revisar y ejecutar por separado.
Las FK se proyectan solo hacia recursos compartidos con el mismo cliente.

Las solicitudes y respuestas, concurrencia, tiempos y actividad tienen límites.
El diagnóstico conserva su puesto single-flight mientras acaba el worker real;
las lecturas MCP mantienen browse_gate hasta drenar el driver, incluso si el cliente
cancela su espera. No se afirma que cancelar un await detiene una sonda o consulta.
EOF/cancelación no detiene servicios ni desconecta sesiones de la GUI.

Revocar/desactivar invalida sus grants y propuestas pendientes. Un borrador ya
abierto por el usuario es suyo y no se borra al revocar al agente. Los datos que ya
recibió un agente pueden viajar a su proveedor y persistir allí; Kubo informa del
contexto compartido pero no controla la retención del cliente externo. No incluye
cuentas de IA, uso gratuito ilimitado ni promesas de funcionamiento offline del modelo.

El puente no ofrece aislamiento frente a malware con los permisos del mismo
usuario/llavero. Al cerrar normalmente pueden quedar entradas MCP obsoletas en el
llavero; no reautorizan tras reabrir (grants nuevos). Desactivar antes de cerrar las
retira. Limpieza automática completa pendiente. No confundir la prueba del protocolo
con una auditoría integral o con interop autenticada de todos los clientes.

## Distribución y verificación

CI de PR sin secretos ni permisos de publicación; releases por flujo mantenido.
No añadir autoactualización o catálogo remoto sin diseño de firma/integridad,
licencias y recuperación. Los checksums no sustituyen autenticidad independiente.
La revisión de seguridad y aceptación debe repetirse por plataforma y versión.
Comandos y resultados reales: docs/VALIDATION.md; alcance MCP: docs/MCP.md.
