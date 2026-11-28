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
