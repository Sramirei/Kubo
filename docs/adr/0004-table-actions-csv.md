# ADR 0004 — Acciones explícitas y transferencia CSV

Fecha: 2026-11-29. Decisión de implementación del alcance pedido por el propietario.
No modifica el stack ni habilita acceso remoto.

La conexión se elimina cerrando únicamente sus sesiones; nunca equivale a DROP
DATABASE. El árbol tiene plegado independiente de la tabla abierta. Menús y barra
comparten destinos y operaciones, accesibles con clic derecho o teclado.

CSV se exporta mediante COPY TO STDOUT: filas completas con comillas y NULL
preservados, sin reutilizar vistas previas truncadas. Un diálogo nativo Rust elige
el destino y tempfile publica el archivo completo. Importar usa un archivo elegido
por el usuario desde el WebView, UTF-8 válido, validación previa y COPY transaccional.
Se acota a 8 MiB/100000 filas/200 columnas en esta entrega; no es un backup completo.
No se persisten sus contenidos en preferencias/logs ni se leen archivos arbitrarios.

Se añade tauri-plugin-dialog, csv, tempfile y bytes. El diálogo usa xdg-portal en
Linux para evitar la familia GTK antigua del feature por defecto, manteniendo
Tauri 2.13; macOS conserva selector nativo. DEB/RPM declaran el portal y recomiendan
un backend del escritorio. AppImage depende del portal del anfitrión. Las
capabilities solo conceden los comandos de dominio, no acceso general JS a fs/dialog.

Renombrar/vaciar/eliminar validan objetos y nombres; no se usa CASCADE. Vaciar y
eliminar requieren nombre completo en UI. Se ejecutan aparte de las transacciones
SQL. Toda escritura de QA se realiza en clusters temporales, nunca sobre datos
personales. Errores de refresco no confunden una operación confirmada con rollback.

Referencias: https://v2.tauri.app/plugin/dialog/ y
https://v2.tauri.app/reference/config/#debconfig.
