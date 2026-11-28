# Contribuir a Kubo

Gracias por ayudar a construir una herramienta local, gratuita y abierta.
Los PR de la comunidad son bienvenidos. La visión y los límites actuales están en
[README](README.md), [requisitos](docs/REQUIREMENTS.md) y [roadmap](docs/ROADMAP.md).

## Antes de programar
Para errores, abre un issue con pasos, versión, sistema y arquitectura. Para
funcionalidades grandes o cambios de arquitectura, acuerda primero el alcance en
un issue y registra un ADR. Evita refactors masivos junto a una corrección puntual.
No prometas soporte de una plataforma sin pruebas en esa plataforma.

## Entorno local
Requisitos e instalación: [desarrollo](docs/DEVELOPMENT.md).
Haz fork, clona tu fork y crea una rama descriptiva desde `main`:

```sh
git clone https://github.com/TU_USUARIO/Kubo.git
cd Kubo
git switch -c feat/descripcion
npm ci
npm run desktop
```

## Preparar un PR
1. Mantén el cambio pequeño, reversible y coherente con el stack existente.
2. Agrega pruebas de comportamiento cuando cambie la lógica y actualiza los documentos.
3. Ejecuta `npm test`, `npm run lint`, `npm run build` y las pruebas Rust relevantes.
4. Incluye capturas si cambia la UI y declara qué plataformas probaste realmente.
5. Abre el PR hacia `main` y completa la plantilla. Un draft permite discutir trabajo parcial.
6. Atiende la revisión. Los cambios nuevos invalidan aprobaciones anteriores.

## Aprobación y merge
Un propietario de código con escritura debe aprobar. CI debe pasar y las
conversaciones deben estar resueltas. No hay auto-merge habilitado para evitar
integraciones sin decisión de mantenimiento. Consulta [gobernanza](GOVERNANCE.md).
Las ejecuciones de CI de contribuidores externos pueden requerir aprobación de un
mantenedor. Nunca uses `pull_request_target` para ejecutar código de un fork con secretos.

El propietario @Sramirei, actualmente único administrador, puede hacer push directo
a `main` o integrar sus PR sin aprobación mediante la excepción de administración.
Esta excepción también se aplica a futuros administradores; los colaboradores con
escritura mantienen los requisitos anteriores. La CI continúa ejecutándose.

## Convenciones
- TypeScript estricto; React funcional; componentes y lógica por feature.
- Rust sin shell interpolado. IPC pequeño, tipado y con permisos mínimos.
- Nunca apropiar procesos externos ni instalar software de sistema sin consentimiento.
- No subir `.env`, credenciales, archivos personales, builds ni datos de bases reales.
- UI en español por ahora; no añadir dependencias pagas o cuentas obligatorias.
- Git lockfiles incluidos; cambios de dependencias explicados en el PR.

## Licencia de las contribuciones
Las contribuciones se ofrecen bajo la licencia del repositorio. Conserva los
avisos de dependencias y confirma que puedes aportar cualquier recurso externo.
No se exige CLA en esta etapa. El nombre y los recursos de marca se documentan en
[marca](docs/BRANDING.md); la licencia del código no garantiza ausencia de derechos
de marca de terceros.
