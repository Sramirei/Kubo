# ADR 0009 — Propiedad de Apache mediante supervisor y tubería privada

Fecha: 2026-12-01. Estado: corrección de implementación para E4.

El cierre normal ejecuta `shutdown()`, pero SIGKILL no ejecuta callbacks ni Drop.
El Apache independiente sobrevivía a Kubo y podía conservar el puerto aunque la
aplicación ya no tuviera su `Child`. No se recupera propiedad leyendo un PID o
señalando lo que escuche en un puerto.

Cada dominio conserva la instancia por dominio y el proveedor existente. Kubo
inicia un proceso ligero del mismo ejecutable en modo interno, antes de arrancar
Tauri. No hay sidecar adicional que instalar, shell, daemon del sistema ni permisos
nuevos. La cabecera JSON de inicio viaja por stdin, con límite de 8 KiB y proveedor
cerrado, y selecciona la configuración privada ya validada por `httpd -t`.

El supervisor tiene un grupo de proceso nuevo e inicia Apache en ese grupo, con
entorno limpio y stdin desconectado de la tubería. Kubo retiene el extremo escritor;
su cierre explícito o la terminación de la app producen EOF. El supervisor envía
SIGTERM al grupo propio y espera hasta dos segundos al maestro. Finaliza con
SIGKILL del grupo, incluido él mismo, para no dejar trabajadores supervivientes.
El supervisor vivo mantiene anclada la identidad del grupo incluso si el maestro
ya salió. Kubo espera al hijo directo al parar y usa SIGKILL sobre su grupo solo
si ese hijo sigue vivo y sin recolectar tras tres segundos.

La finalización por SIGKILL del supervisor forma parte del protocolo de parada,
no indica que la petición de parada de Kubo haya fallado. Las salidas de Apache
siguen drenándose al buffer acotado ya existente. Al perder la app, un pipe de
logs cerrado no debe impedir la limpieza del supervisor.

La implementación usa primitivas Unix disponibles en macOS y Linux; su validación
local corresponde a macOS. CI Linux ejecutará las regresiones reales de dominios.
No se afirma validación de Linux sin esa corrida. No resuelve procesos huérfanos
creados por versiones anteriores ni promete supervivencia a una terminación
independiente del propio supervisor; no adopta esos procesos.

Pruebas: cierre de la tubería, muerte SIGKILL de un padre de prueba con un PHP
activo, liberación de puerto, conservación de listener ajeno y proyecto. El
harness usa el mismo núcleo con una entrada de test en lugar del arranque Tauri.
El modo interno del ejecutable compilado se verifica por separado.
