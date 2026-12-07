# Plan: URLs sin puerto y HTTPS local

Estado: diseño para revisión, sin código. Desarrolla la opción 3 del
[ADR 0016](adr/0016-ports-and-local-https.md). Alcance: macOS y Linux; Windows queda fuera
hasta que existan dominios gestionados allí.

## Objetivo
Que `https://mi-app.test/` y `http://mi-app.localhost/` abran el Apache propio de Kubo sin
puerto en la URL, sin ejecutar Apache ni PHP con privilegios y de forma totalmente
reversible.

## Arquitectura

```text
navegador ─ 80/443 ─► kubo-proxy (usuario normal) ─ Host/SNI ─► 127.0.0.1:<puerto alto> ─► Apache de Kubo
                ▲
   launchd Sockets / systemd .socket abren 80 y 443 y entregan el descriptor
```

1. **Los puertos los abre el sistema, no Kubo.** Una unidad de launchd (macOS) o una unidad
   `.socket` de systemd (Linux) enlaza `127.0.0.1` y `::1` en 80 y 443 y pasa el descriptor al
   proxy. El proxy se ejecuta como el usuario, sin root ni `CAP_NET_BIND_SERVICE`. El
   privilegio se usa una sola vez, al instalar la unidad.
2. **`kubo-proxy`**: binario pequeño y separado de la aplicación, con `tokio`, `hyper` 1 y
   `rustls`. No implementa HTTP a mano. Soporta WebSocket y respuestas en streaming (HMR de
   Vite, SSE). HTTP/1.1 primero; HTTP/2 se evalúa después.
3. **Rutas**: `routes.json` en la carpeta de datos del usuario, con `nombre → puerto`. Kubo lo
   reescribe de forma atómica al iniciar o detener un dominio; el proxy lo recarga al cambiar.
   Solo acepta destinos `127.0.0.1` y puertos 1024–65535, nunca nombres ni IP remotas.
4. **Resolución**: sin cambios. `.localhost` lo resuelve el navegador y `.test` usa la línea de
   hosts del [ADR 0015](adr/0015-consented-hosts-resolution.md).

## Autoridad local y certificados
- Kubo genera una CA propia en el equipo con `rcgen`, con **restricción de nombres**: solo
  `.test` y `.localhost`. Aunque alguien robe la clave, no puede emitir certificados válidos
  para otros dominios en los clientes que respetan la restricción.
- Clave de la CA con permisos 0600 en la carpeta de datos del usuario, fuera del repositorio
  y de las copias de seguridad por defecto. El certificado público es lo único que se instala
  como confiable.
- Certificados por dominio generados por Kubo al crear el dominio, de corta vida (por ejemplo
  90 días) y renovados al iniciar. El proxy elige el certificado por SNI.
- **Confianza**, siempre tras mostrar qué se instalará y pedir consentimiento:
  - macOS: `security add-trusted-cert` en el llavero del usuario, solo para SSL.
  - Linux: almacén del sistema (`update-ca-certificates` o `update-ca-trust`, con `pkexec`) y,
    si hay `certutil`, la base NSS de Chrome y Firefox. Si falta, se informa en vez de fallar.
- **Retirada**: un botón quita la confianza, borra la CA y los certificados y verifica el
  resultado.

## Modelo de amenazas
| Riesgo | Mitigación |
| --- | --- |
| El proxy queda expuesto en la red | Enlace solo a `127.0.0.1` y `::1` desde la propia unidad del sistema; prueba que falla al conectar desde otra interfaz |
| Otro usuario del mismo equipo usa el puerto 80 | Se declara un proxy por equipo y un solo usuario de Kubo; si el puerto está ocupado se informa y no se instala |
| Un proceso local reescribe `routes.json` | Ya puede ejecutar código como el usuario; el daño se acota a destinos de loopback, sin SSRF hacia redes |
| Rebinding de DNS o `Host` inesperado | Un `Host` o SNI que no está en las rutas recibe 421; no hay ruta por defecto |
| Robo de la clave de la CA | Restricción de nombres, permisos 0600, vida corta de las hojas y retirada con un clic |
| Sustitución del binario del proxy | Se instala en una ruta propiedad de root (`/usr/local/libexec/kubo`) con SHA-256 verificado; firma y notarización antes de una versión estable |
| Inyección o contrabando de peticiones | Parser de `hyper`, límites de cabeceras y de cuerpo, sin reescribir cabeceras salvo `X-Forwarded-*` |
| Cambios que no se pueden deshacer | Desinstalación verificada: unidad, binario, rutas, CA y confianza |

## Instalación y retirada
Mismo patrón que el ADR 0015: el ejecutable de Kubo en modo `--kubo-proxy-install` y
`--kubo-proxy-remove`, elevado con `osascript` o `pkexec`, que acepta una lista cerrada de
acciones, muestra antes los archivos exactos que escribirá (plist o unidad y binario) y
comprueba la revisión de lo revisado. Escribe solo dentro de rutas fijadas en el código. No
guarda ni recibe contraseñas.

## Hitos y criterios de aceptación
1. **Proxy HTTP**: enruta por `Host`, WebSocket, 421 para desconocidos y recarga de rutas.
   Pruebas de integración que lo levantan en un puerto alto contra un servidor falso, y prueba
   de que no atiende en interfaces no loopback.
2. **Instalación en macOS** con launchd `Sockets`: instalación, uso y retirada probados en un
   Mac real, con reinicio de por medio.
3. **Instalación en Linux** con `.socket` de systemd, en Ubuntu 22.04 y 24.04 reales.
4. **CA y HTTPS**: generación, restricción de nombres verificada con un cliente real,
   confianza y retirada en Safari/Chrome (macOS) y Chrome/Firefox (Linux).
5. **Interfaz** en Configuración: interruptor «URLs sin puerto», estado (puerto 80/443 libre,
   instalado, confiable), instalar y retirar. La URL del dominio deja de llevar puerto cuando
   está activo.
6. **Documentación y release**: DOMAINS, INSTALLATION, ADR actualizado y notas con límites.

## Interacción con lo existente
- Si 80/443 ya están ocupados (XAMPP, Nginx, Valet), la detección de dominios de Kubo muestra
  el conflicto y se ofrece no instalar el proxy.
- Apache sigue en `127.0.0.1:<puerto alto>`; no cambia su supervisor ni su limpieza.
- El diagnóstico informa si el proxy está instalado, activo y con certificados vigentes.

## Decisiones tomadas (2026-12-06)
- **Firefox en Linux:** `certutil` es opcional. Si existe, Kubo importa la CA en las bases NSS de
  Chrome y Firefox; si no, lo informa y documenta la importación manual. No se exige como requisito.
- **HTTP/2:** fuera del primer corte. Se entrega HTTP/1.1 con WebSocket; HTTP/2 se evalúa tras
  validar el hito 4.
- **Vida de los certificados:** hojas de 90 días, renovadas al iniciar un dominio cuando
  quedan menos de 30. La CA dura 5 años y el diagnóstico avisa 60 días antes de que venza.
- **Binario del proxy:** el propio ejecutable de Kubo en modo `--kubo-proxy`, igual que ya
  ocurre con el supervisor y el helper de hosts. Se evita un segundo artefacto que firmar y
  verificar. La instalación copia ese ejecutable a la ruta propiedad de root y se repite al
  cambiar de versión.

Antes del hito 1: las dependencias nuevas (`hyper`, `tokio`, `rustls`, `rcgen`) cambian
`Cargo.lock`, y la CI usa `--locked`. El lockfile debe actualizarse con `cargo` en un equipo con
Rust 1.100 y revisarse junto con las licencias en `DEPENDENCIES.md`.

## Verificación
Los hitos 2 a 4 exigen equipos reales con macOS y Linux. La CI cubre las pruebas del proxy y de
la generación de certificados, no la instalación del sistema. Cada resultado se registra en
[VALIDATION](VALIDATION.md).
