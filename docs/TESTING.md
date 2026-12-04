# Ayúdanos a probar Kubo

Descarga **0.2.0-alpha.1** desde [GitHub Releases](https://github.com/Sramirei/Kubo/releases).
Es una prerelease para pruebas; plataformas y límites en las notas del release.
No hace falta tener XAMPP, Apache, PHP, MySQL ni PostgreSQL instalados.

## Recorrido recomendado

1. Instala el paquete correspondiente a tu sistema y abre Kubo.
2. En el asistente selecciona Apache/PHP + MySQL; puedes añadir PostgreSQL.
   Revisa destino, licencias y puertos, escribe una contraseña de prueba y confirma.
3. Espera el resultado por componente. En Inicio verifica las tres instancias
   seleccionadas y abre Apache/PHP. Debe verse una respuesta PHP, no su código.
4. Pulsa Conectar en la base propia, introduce la contraseña elegida y crea
   una base/tabla/fila descartable desde el editor.
5. Detén y reinicia la instancia con sus confirmaciones. Vuelve a consultar la
   fila para comprobar persistencia. Cierra Kubo y verifica que los servicios
   propios dejen de responder; abre de nuevo y utiliza Iniciar propios.
6. Repite el asistente desde Catálogo: no debe duplicar las instancias preparadas.
   Opcionalmente cancela una selección y reintenta. Una preparación incompleta
   conserva archivos/puerto: sigue el error y utiliza otro puerto para reintentar.
7. Si tienes XAMPP u otro servidor, conecta por separado con tus credenciales.
   Kubo no debe modificar su configuración ni detener sus procesos.

## Reporte útil

Usa [Reporte de prueba alpha](https://github.com/Sramirei/Kubo/issues/new?template=alpha_test.yml)
e incluye versión, archivo descargado, sistema/arquitectura, si el equipo estaba
limpio, componentes seleccionados, pasos, resultado esperado/real y mensaje visible.
Puedes adjuntar una captura revisada y logs sin secretos. No adjuntes bases reales,
contraseñas, tokens, archivos de usuario ni rutas personales que no quieras publicar.

Si el instalador del sistema o Gatekeeper bloquea Kubo, reporta ese mensaje exacto.
No es necesario desactivar la seguridad del sistema para participar. Para contrastar
lo verificado por desarrollo, consulta [VALIDATION](VALIDATION.md).
