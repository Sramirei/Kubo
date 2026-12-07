# Ejecución: publicación, dominios, proyectos y MCP

Orden autorizado por el usuario el 7 de diciembre de 2026. Mantener entregas
pequeñas; no incluir los cambios locales de HTTPS de otra rama.

## 1. Cerrar publicación
1. Reproducir el borrado prematuro del smoke con un proceso real que escribe al cerrar.
2. Esperar cierre, acotar terminación y reintentos sobre la carpeta temporal propia.
3. Compilar funciones Unix de hosts/PHP-FPM solo en Unix; conservar las regresiones.
4. Preparar 0.3.0-alpha.2: el tag 0.3.0-alpha.1 ya existe y no debe moverse.
5. Ejecutar tests, lint, build, fmt, Clippy y reglas del PR; revisión del cambio.
6. Comprobar CI y paquetes nativos de las tres plataformas antes de publicar.

## 2. Dominios existentes
Integrar `feat/detect-local-domains` después del cierre anterior. Revisar el
descubrimiento de solo lectura, incorporación explícita, preservación de archivos
ajenos y formato Rust; validar IPC, interfaz y proveedores sin tocar hosts reales.

## 3. Proyectos y runtimes
Concretar un incremento que gestione procesos propios por proyecto, con comandos
estructurados, puertos y salud, antes de prometer soporte React/Vite o SSR.
Registrar el diseño y los cambios de arquitectura que requieran acuerdo.

## 4. MCP operativo
Ampliar M1 reutilizando operaciones verificadas de proyectos, servicios y dominios.
Permisos por recurso y aprobación vinculada al cambio para acciones sensibles;
ninguna ejecución arbitraria ni aprobación otorgada por el propio agente.

## Evidencia inicial
- Windows: Clippy falla por `hosts::transform` y `PhpSettings::fpm` sin uso.
- Linux: el recorrido funcional terminó; falló el borrado con `ENOTEMPTY` después.
- Regresión local: el comportamiento previo borra el directorio antes de que el
  proceso termine su última escritura; el cierre esperado permite completarla.

Los resultados finales se registran en `docs/VALIDATION.md`. Las fases siguientes
no se consideran implementadas por aparecer en este plan.
