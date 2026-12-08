# ADR 0017 — Detección de dominios locales existentes y edición de los gestionados

Fecha: 2026-12-06. Estado: implementada; pendiente de verificación nativa en macOS, Linux y Windows reales (ver [VALIDATION](../VALIDATION.md)).

## Contexto

Kubo solo mostraba los dominios que él mismo había creado. Quien ya tiene sitios locales (entradas en `hosts`, virtual hosts de XAMPP, MAMP, Homebrew, Apache o Nginx del sistema, o sitios de Laravel Valet/Herd) no los veía y no podía gestionarlos desde la aplicación. Tampoco había forma de cambiar la carpeta, el puerto o el proveedor de un dominio de Kubo sin eliminarlo y crearlo de nuevo.

## Decisión

1. **Detección de solo lectura.** `domains::detect` lee, con límites de tamaño y de cantidad de archivos, el archivo `hosts` y las configuraciones de Apache, Nginx y Valet/Herd de ubicaciones conocidas por plataforma. Extrae nombre, carpeta pública, puerto y origen, y fusiona las coincidencias por nombre. No escribe, no eleva privilegios, no inicia procesos y no interpreta el contenido de los sitios.
2. **Sin editar configuración ajena.** Kubo no modifica `hosts`, Apache ni Nginx de otras herramientas desde un dominio detectado: sería apropiarse de un servicio externo y exigiría privilegios, lo que contradice [ADR 0007](0007-local-domains.md) y [ADR 0015](0015-consented-hosts-resolution.md). La acción para un dominio detectado es **Importar**: abre el formulario de creación con nombre, carpeta y puerto sugeridos (puerto libre en Kubo, distinto del que declare el servidor externo). Desde ahí el dominio es de Kubo y admite todas sus acciones.
3. **Nombres admitidos.** Kubo solo acepta `.test` y `.localhost`. Un nombre detectado con otra terminación (`.local`, `.dev`…) se importa con la sugerencia `<primera-etiqueta>.localhost`; si no se puede convertir, no es importable y se explica el motivo.
4. **Filtro de ruido.** Una entrada de `hosts` sin otro origen solo se muestra si parece un nombre de desarrollo (una sola etiqueta o terminación `test`, `localhost`, `local`, `dev`, `lan`, `loc`). Se omiten `localhost`, `*.docker.internal`, `broadcasthost`, direcciones que no son de loopback y dominios de ejemplo (`example.com|net|org`), para no inundar la lista con listas de bloqueo de anuncios.
5. **Edición de dominios gestionados.** `DomainManager::update` cambia carpeta del proyecto, puerto y proveedor de un dominio **detenido**, con las mismas validaciones que la creación y puertos únicos. El nombre es la identidad: renombrar es crear otro dominio y eliminar el anterior, porque el nombre determina la línea de `hosts` que Kubo posee y la carpeta de configuración.
6. **Windows.** La detección funciona en Windows (hosts, XAMPP y Laragon) porque solo lee. Importar y editar siguen indisponibles allí porque los dominios gestionados no existen en Windows (ver CHANGELOG 0.2.0-alpha.2).

## IPC

`domain_detect` (no requiere que el registro de dominios haya cargado) y `domain_update { domain, input }`, ambos con permiso explícito para la ventana local.

## Límites conocidos

- Las rutas y formatos de MAMP, Herd y Laragon se tomaron de su estructura habitual, sin instalación real para probarlas. Una ubicación distinta no se detecta.
- No se resuelven `Include`, variables de Apache ni `include` de Nginx: solo se leen los archivos listados y, en carpetas, los archivos de su primer nivel.
- No se comprueba si el servidor externo está en ejecución ni si el puerto detectado responde.
