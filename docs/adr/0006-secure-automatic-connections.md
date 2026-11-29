# ADR 0006 — Contraseñas en almacén nativo y conexión automática

Estado: implementación solicitada explícitamente 2026-11-29. Sustituye la limitación
«sin contraseña» del ADR 0005; conserva Tauri/Rust y perfiles de metadatos locales.

El usuario requiere guardar la contraseña sin mostrarla y reconectar al abrir Kubo.
Se usa keyring 3.6.3 con backends explícitos: apple-native en macOS y Secret Service
asíncrono con Tokio/crypto-rust en Linux. Se fija el API 3.x pequeño ya comprobado;
no se habilitan adaptadores de otras plataformas ni un fallback en memoria en producción.
[API y backends](https://docs.rs/keyring/3.6.3/keyring/). Es MIT/Apache-2.0.

## Flujo
Después de autenticar, JavaScript envía sessionId y profileId. Rust obtiene la
contraseña de Config de la sesión, guarda el secreto con servicio
`dev.kubo.desktop.database` y usuario lógico profileId, y persiste metadata con
`autoConnect: true`. No existe un comando IPC que devuelva secretos. Los errores
son mensajes fijos: no se serializa Debug ni bytes de errores de keyring.
Los valores se codifican como una cadena JSON dentro del almacén seguro, para
representar también la contraseña vacía sin depender del soporte de secretos vacíos.

El acceso se serializa y se ejecuta en spawn_blocking. Si guardar metadata falla,
se restaura la credencial anterior o se elimina la entrada nueva; una falla de
compensación se informa. Si el almacén está bloqueado o ausente, se conserva la
conexión activa y se avisa que no se guardó; nunca se escribe texto plano en archivo.
Eliminar un perfil automático borra su credencial. Cambiar/renombrar base conserva
el ID y el secreto. Desconectar mantiene ambos. Perfiles antiguos sin autoConnect
requieren una entrada explícita de contraseña: no se inventa ni se busca en configs.

Al arrancar, el renderer restaura secuencialmente los perfiles automáticos y muestra
fallos con reintento explícito. No hay bucles ni reconexión durante una consulta.
El núcleo serializa y hace idempotente la restauración de un mismo perfil para
impedir sesiones duplicadas. Continúa el máximo de cinco sesiones. El SO puede
solicitar acceso o desbloqueo del llavero; Kubo no captura esa contraseña del sistema.

## Validación
Pruebas con SecretStore en memoria: separación, borrado, compatibilidad y compensación.
Prueba nativa explícita crea/lee/elimina una entrada temporal propia en Keychain.
`node scripts/test-postgres.mjs --secure-store` autentica en PostgreSQL desechable,
guarda la credencial, cierra la sesión, crea otro DatabaseState y reconecta leyendo
el almacén nativo; comprueba restauración idempotente y limpia el perfil/secreto.
No utiliza el PostgreSQL personal ni lee entradas ajenas del llavero.
Linux necesita Secret Service en la sesión de escritorio; su validación real se
registra aparte de compilación/tests con almacén en memoria.
