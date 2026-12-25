# Sistema visual
Implementación inicial: tokens en `src/styles.css`, composición derivada de las
referencias históricas y [revisión de diseño](DESIGN_REVIEW.md). Se conservan los
controles de ventana del SO. El tema oscuro solicitado es fijo en esta fase;
apariencia clara/sistema queda pendiente, sin añadir un selector ficticio.

Referencia aprobada: interfaz oscura minimalista tipo macOS/iOS. Revisar primero las imágenes y HTML originales de mockups/. El prototipo incluye Inicio, Proyectos, Bases de datos, Catálogo, Lenguajes, Dominios, Herramientas y Configuración.

Preservar sidebar, jerarquía tranquila, tarjetas redondeadas, buscador, estados de servicios, acciones Iniciar todo/Detener todo y proyectos recientes. Acento púrpura moderado, sin saturar. Preferir controles compactos, iconos lineales y espaciado consistente. Usar fuentes del sistema, no redistribuir fuentes propietarias.

Propuesta: tokens semánticos (surface, border, text, muted, accent, success, warning, danger), foco visible, navegación por teclado, reducción de movimiento, estados vacíos/cargando/error. Revisar contraste. Los colores y medidas exactos deben derivarse del HTML original, no inventarse como diseño aprobado. Cambiar marca visible a Kubo en la implementación nueva.

## Marca recibida durante la primera fase
La marca provisional de capas se sustituyó por el cubo K de los PNG suministrados.
El símbolo metálico se usa en UI y escritorio; la variante más plana en favicon.
Las fuentes originales y su procedencia se documentan en BRANDING.md.

## Texto y ayuda contextual
La interfaz muestra nombres de sección, acciones, datos reales, instrucciones y
avisos de disponibilidad o error. No incluye eslóganes, subtítulos decorativos,
etiquetas de fase ni pies promocionales. Las fases se consultan en el roadmap.
Inicio usa su nombre como título; la versión completa se consulta en Configuración.

La navegación y los controles ofrecen tooltips breves que explican su función.
Las funciones pendientes indican que todavía no están disponibles, sin prometer
una acción que la alpha no ejecuta. La ayuda aparece con mouse o foco de teclado,
permanece al pasar el puntero sobre ella y se cierra con Escape o al activar el
control. Se muestra una sola ayuda a la vez y se mantiene dentro de la ventana.
Los controles deshabilitados tienen un contenedor enfocable para consultar el motivo.
Las instrucciones y los errores necesarios no dependen de un tooltip.

Inicio muestra únicamente herramientas con instalación confirmada por el
diagnóstico (`binaryStatus: detected`), independientemente de su disponibilidad
en un puerto. Una búsqueda no hace aparecer herramientas ausentes. Si no se
detecta ninguna instalación, se muestra un estado vacío distinto de una búsqueda
sin coincidencias. Herramientas conserva el informe completo de detección,
incluyendo resultados no encontrados o sin verificar.

Una lectura fallida nunca se presenta como lista vacía: el estado vacío aparece solo
después de leer correctamente. Los textos de error usan `--danger`, con contraste
mínimo de 4,5:1 comprobado en `src/styles.test.ts`. Los pendientes del roadmap no se
anuncian en la interfaz.
