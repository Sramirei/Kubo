# ADR 0002 — Adoptar instalaciones existentes para diagnóstico

Fecha: 2026-11-28. El usuario autoriza verificar y reutilizar Node, XAMPP y PostgreSQL
instalados en su Mac. Complementa ADR 0001; el control de procesos externos sigue excluido.

## Problema confirmado
La búsqueda inicial no incluía XAMPP, PostgreSQL del instalador oficial ni gestores
de versiones en una sesión gráfica sin PATH interactivo. Confundía ausencia en las
rutas revisadas con una experiencia incompleta para herramientas realmente instaladas.

## Decisión
- Proveedores conocidos: XAMPP macOS/Linux, instalador PostgreSQL, Postgres.app,
  Homebrew, PATH absoluto, NVM, FNM, Mise/asdf y rutas estándar.
- Canonicalizar y deduplicar ejecutables; mostrar proveedor, ruta y alternativas.
  Priorizar XAMPP para su stack y PostgreSQL del instalador si existen. Node respeta
  PATH actual y descubre NVM sin ejecutar un shell de login.
- Consultar versiones de la instalación seleccionada con argumentos constantes:
  node --version; php -n --version; httpd -v; mysqld --no-defaults --version;
  postgres --version; python3 -I -S --version; mongod --version.
- Sin shell, stdin cerrado, entorno limpio (sin NODE_OPTIONS, PG*, DYLD_*), cwd /,
  stdout/stderr acotados y timeout. El proceso y sus descendientes se terminan al
  vencer el plazo. libc, dependencia ya transitiva de Tauri, se declara directamente
  para terminar grupos Unix sin invocar un shell ni un programa kill externo.
- PostgreSQL: pg_isready de una instalación conocida, sólo loopback y puerto fijo,
  sin leer credenciales ni consultar datos. Distinguir acepta/rechaza/no responde.
  El estado no demuestra que el binario seleccionado sea dueño del listener.
- Todos los proveedores siguen externos: no se reemplazan, reinician o detienen.

## Entrega y pruebas
1. Restaurar metadatos ocultos faltantes al trasladar la raíz; activar MIT confirmada.
2. Pruebas de proveedores sin PATH, deduplicación, versiones, timeout, entorno y salida.
3. Conectar el informe a UI; mostrar rutas y alternativas, disponibilidad y licencia.
4. Validar con instalaciones reales y auditar cada sección; documentar límites.
5. CI macOS/Linux, instaladores alpha y protección del repositorio tras bootstrap.

La ejecución de --version es un cambio explícito respecto al diagnóstico inicial.
No se recibe un comando, ruta o puerto arbitrario por IPC. No se incluyen archivos
de XAMPP/PostgreSQL ni sus datos en Git; sólo código y fixtures propias.
