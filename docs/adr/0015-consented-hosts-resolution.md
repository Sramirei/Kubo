# ADR 0015 — Resolución `.test` aplicada con autorización del sistema

Fecha: 2026-12-05. Estado: **propuesto**; pendiente de revisión del propietario y
de aceptación nativa en macOS y Linux. Completa lo que ADR 0007 dejó pendiente.

## Decisión
Kubo añade o quita una única línea marcada (`127.0.0.1 x.test # kubo-domain:x.test`)
después de que la persona revise el diff y el sistema autorice la operación:
`osascript … with administrator privileges` en macOS y `pkexec` en Linux. Kubo no
recibe ni guarda contraseñas y la ventana nunca se ejecuta como root.

El proceso elevado es el propio ejecutable en modo `--kubo-hosts-helper`. Solo
acepta `add|remove`, un dominio `.test` validado y el SHA-256 del archivo revisado;
la ruta `/etc/hosts` está fijada en el código. Rechaza enlaces simbólicos, cambios
posteriores a la revisión, archivos no UTF-8 o mayores de 8 MiB, y entradas ajenas.
Guarda `/etc/hosts.kubo-backup` y publica de forma atómica conservando dueño y modo.

## Riesgos y límites
- Se eleva un binario que puede ser escribible por el usuario (app arrastrada a
  Applications). Un atacante con ese acceso podría sustituirlo antes de autorizar.
  Para una versión estable: firma, notarización y helper instalado propiedad de root.
- AppImage no puede elevarse desde su montaje; se informa y queda la edición manual.
- Linux requiere `pkexec` y un agente de autorización gráfico.
- No se conservan etiquetas SELinux ni atributos extendidos; Fedora/RHEL sin aceptar.
- Eliminar el dominio no toca hosts: la interfaz avisa para quitar antes la línea.
- No añade puertos 80/443, HTTPS ni comodines DNS.
