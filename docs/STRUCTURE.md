# Estructura y funcionamiento

```text
src/
  App.tsx                       navegación y composición de pantallas
  styles.css                    tokens y reglas del tema oscuro
  features/diagnostics/
    types.ts                    contrato IPC
    client.ts                   transporte Tauri; web informa indisponibilidad
    useDiagnostics.ts           carga, cancelación, error y actualización
    ServiceCard.tsx             evidencia por herramienta
src-tauri/
  src/lib.rs                    registro del comando y arranque Tauri
  src/diagnostics.rs            informe, versiones y disponibilidad
  src/discovery.rs              proveedores y rutas por plataforma
  src/probe.rs                  sondas sin shell, acotadas y con timeout
  src/diagnostics/tests.rs      fixtures y sockets reales
  capabilities/                 permisos de la ventana local
  permissions/                  permisos generados del comando
  tauri*.conf.json              ventana, CSP, iconos y paquetes por SO
  icons/                        PNG e ICNS derivados de la marca
assets/brand/                   originales, hashes y fuente de icono de app
public/                        marca optimizada, favicon y manifest de vista web
scripts/                       launcher, assets, smoke nativo y releases
tests/                         smoke de navegador
.github/                       CI, releases, CODEOWNERS y plantillas
docs/                          producto, arquitectura, evidencia y guías
```

## Recorrido de un diagnóstico
1. React monta la pantalla e inicia una solicitud asincrónica.
2. `client.ts` comprueba Tauri; fuera del escritorio devuelve un error explicativo.
3. `inspect_environment` pasa el trabajo a un hilo bloqueante del runtime.
4. Rust descubre proveedores y ejecutables, deduplica enlaces y consulta la versión
   seleccionada con argumentos constantes y timeout.
5. Comprueba puertos predefinidos en IPv4/IPv6 local; PostgreSQL usa pg_isready
   sin credenciales ni consultas de datos.
6. Serde serializa el informe camelCase; React muestra evidencia y límites.
7. Actualizar limpia la captura previa y descarta respuestas de solicitudes canceladas.

## Contrato de confianza
`detected` significa que hay un archivo ejecutable en una ruta revisada;
`not_found` no demuestra desinstalación; `unknown` expresa incertidumbre.
`open` sólo demuestra que se aceptó una conexión TCP. Nunca determina propiedad,
salud o identidad del proceso. `version` contiene una versión verificada o null si la sonda falla.
`processStatus` permanece unknown: versión y readiness no atribuyen propiedad del
listener a un binario. `healthStatus` distingue accepting/rejecting/not_responding/unknown. `ownership` es external: no hay acciones de control.

El único IPC no recibe rutas, puertos ni comandos del frontend. La UI no tiene
permisos de filesystem o shell. No se crea base de datos local, proyecto de muestra,
cuenta o archivo de preferencias. Módulos futuros se incorporan por adaptadores,
sin convertir el frontend en un backend de sistema.
