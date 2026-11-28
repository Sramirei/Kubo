# Revisión de referencias — 2026-11-28

La interfaz es una utilidad de escritorio: su identidad está en la calma visual
y la lectura rápida del entorno local. Se conserva la composición del PNG y HTML,
con superficies oscuras, sidebar de 240 px, iconos lineales, bordes finos y tarjetas
redondeadas. No se ha recibido una segunda imagen pese a la mención documental.

## Lo que funciona
- Sidebar estable y etiquetas reconocibles en español.
- Servicios en primer plano y proyectos recientes como segundo nivel.
- Fuentes del sistema y escala tipográfica compacta.

## Ajustes para la aplicación real
- Alta: los toggles del prototipo no prueban estado real. Sustituirlos por evidencia
  de diagnóstico hasta que exista control de procesos propios.
- Alta: retirar números de CPU/RAM, proyectos y avatar simulados; usar estados vacíos.
- Media: conservar controles de ventana del SO. `windows.md › Best practices`:
  “Avoid creating custom window UI.”
- Media: dar etiquetas a iconos, foco visible, búsqueda por teclado y estados de
  carga/error. `accessibility.md` y `layout.md` fundamentan adaptación e interacción.
- Media: color y texto explican cada estado; un puerto abierto no será una luz verde
  de servicio activo. Mantener tamaño base de 14 px y secundarios de 12 px.

Referencias leídas de la skill apple-design: cross-platform, designing-for-macos,
accessibility, layout, typography, color, sidebars y windows. Los ajustes de marca
y la selección del acento púrpura son juicio de implementación basado en docs.
Contraste y smoke del resultado se registran en VALIDATION.md; el PNG por sí solo
no prueba accesibilidad ni comportamiento.
