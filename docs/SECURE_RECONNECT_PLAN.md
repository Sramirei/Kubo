# Credenciales y reconexión automática

Petición 2026-11-29: guardar la contraseña sin mostrarla y reconectar al iniciar.

1. Almacén nativo: Keychain macOS / Secret Service Linux; nunca contraseña en JSON,
   localStorage, argv o logs. No fallback en texto plano si el almacén falla.
2. Guardar desde sesión ya autenticada usando su Config en Rust; el frontend solo
   envía el ID de la sesión y del perfil. El secreto no vuelve a JavaScript.
3. Perfil versionable y compatible: autoConnect por defecto false para anteriores;
   nuevas conexiones guardadas lo activan. Migrar solicitando una vez la contraseña.
4. Reconexión secuencial de perfiles al iniciar, errores por conexión/reintento,
   sin duplicados con StrictMode ni reintentos infinitos. Máximo cinco sesiones.
5. Renombrar/cambiar base conserva secreto con el mismo ID; eliminar borra secreto.
6. Tests memoria aislados, integración real con Keychain en entrada temporal propia
   si el sistema lo permite, PostgreSQL desechable y renderer. No tocar secretos ajenos.

Dominios y ampliación de estructura se ejecutan en tareas separadas, con propiedad
exclusiva de archivos nuevos; integración IPC y App a cargo de este chat.
