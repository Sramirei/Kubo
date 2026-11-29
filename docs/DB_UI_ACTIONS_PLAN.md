# Acciones del administrador PostgreSQL

Alcance solicitado el 29 de noviembre de 2026, dentro del diseño ya aprobado.

1. Árbol plegable por conexión/base, acciones visibles para quitar una conexión
   concreta sin borrar su base. Conservar las demás sesiones y pedir confirmación.
2. Menú accesible de tabla, abierto con clic derecho, botón de acciones o teclado;
   barra Datos/Estructura/SQL/Insertar/Importar/Exportar/Operaciones.
3. Selección de registro y botones con texto Editar/Duplicar/Eliminar; menú de
   registro, doble clic para editar y motivos visibles cuando no se pueda editar.
4. Exportar tabla completa CSV mediante selector nativo y escritura incremental
   a archivo temporal, publicar solo al terminar. Importar CSV UTF-8 con cabeceras,
   vista previa y una transacción atómica. Límites de importación explícitos.
5. Operaciones reales: renombrar, vaciar y eliminar tabla/vista; validar nombres y
   objeto, RESTRICT sin CASCADE, confirmar destino, no tocar bases personales en QA.
6. Regresiones de UI, integración PostgreSQL aislada para CSV/rollback/DDL, pruebas
   de menús con teclado y smoke. Documentar lo realizado y límites, vigilar target.

Se mantienen sesiones en memoria, credenciales sin persistir y el motor PostgreSQL
actual. CSV no es un backup completo. No se agregan botones de motores/formats no
implementados. Añadir tauri-plugin-dialog para el guardado nativo, csv para validar
cabeceras/filas y tempfile para publicar archivos completos sin dejar parciales.

## Resultado de esta entrega
Implementados los seis puntos. Evidencia y límites en VALIDATION.md; instrucciones
en DATABASES.md. El smoke nativo Linux usa datos desechables y verifica menú,
plegado, insertar con identidad, CSV y retirada de conexión. Guardar/cancelar el
diálogo nativo requiere QA manual del escritorio, separada de la prueba del
exportador y de la importación real por IPC.
