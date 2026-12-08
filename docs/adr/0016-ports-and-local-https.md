# ADR 0016 — URLs sin puerto y HTTPS local

Fecha: 2026-12-05. Estado: **opción 3 elegida por el propietario el 2026-12-06**; diseño
en [HTTPS_LOCAL_PLAN](../HTTPS_LOCAL_PLAN.md); sin implementar.

## Problema
Los dominios usan HTTP en puertos desde 1024 y la URL conserva el puerto. XAMPP
permite 80/443 porque Apache arranca con privilegios.

## Opciones
1. **Apache como root.** Rechazada: ejecutaría PHP del usuario con privilegios.
2. **Redirección de puertos del sistema** (`pf` en macOS, `nftables` en Linux) de
   80/443 de loopback a puertos altos, instalada con consentimiento y reversible.
   Cambia reglas del sistema y puede chocar con otras.
3. **Proxy propio mínimo con privilegio acotado** (launchd/systemd, o
   `CAP_NET_BIND_SERVICE` en Linux) que solo reenvía por nombre a puertos de
   loopback. Más control, pero añade un componente privilegiado que mantener.

Para HTTPS: una autoridad local generada en el equipo, con la clave fuera del
repositorio, confiada solo tras consentimiento y con opción de retirarla.

## Propuesta
Evaluar primero la opción 3, con HTTPS en el proxy, y exigir antes: modelo de
amenazas, instalación y retirada verificadas en macOS y Linux, y pruebas de que no
escucha fuera de loopback. Hasta entonces la URL mantiene el puerto.
