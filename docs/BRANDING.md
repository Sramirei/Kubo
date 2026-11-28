# Marca y recursos

Los siete PNG suministrados por el titular del proyecto se preservan byte a byte en
`assets/brand/sources/`. `sources.json` relaciona nombre original, nombre estable
y SHA-256. Los archivos que dejó el usuario en la carpeta padre no se modifican.

| Fuente | Uso |
|---|---|
| symbol-metallic.png | Marca de la UI e icono de escritorio |
| symbol-flat.png | Favicon de tamaños pequeños |
| logo-horizontal.png | Logotipo horizontal transparente para superficies claras |
| logo-on-dark.png | Logotipo completo oscuro, documentación |
| logo-stacked.png | Variante vertical conservada |
| brand-background.png | Material de presentación conservado, no fondo de la utilidad |
| logo-original.png | Referencia inicial conservada |

`npm run brand:generate` usa Sharp como dependencia de desarrollo para recortar
margen transparente, escalar y convertir formatos. No redibuja ni modifica la
identidad. El icono de escritorio tiene margen de seguridad; el favicon usa la
variante más simple para legibilidad a 16 px. El logo provisional de capas fue
sustituido por los recursos entregados.

Salidas: PNG de UI, ICNS macOS, PNG Linux, ICO 16/32/48, favicon SVG con PNG
embebido, apple-touch-icon opaco, iconos 192/512 y manifest. El SVG es un contenedor
ráster, no un vector trazado. El manifest describe la vista web de desarrollo y
no convierte Kubo en PWA ni habilita diagnóstico fuera de Tauri.

No se necesitan nuevas imágenes generadas para esta fase. Los iconos de navegación
son Lucide ISC, independientes del logotipo. El código de las fuentes y las imágenes
incluidas conserva la política de licencia que establezca el titular del proyecto;
las contribuciones de marca deben indicar su procedencia y derechos.
