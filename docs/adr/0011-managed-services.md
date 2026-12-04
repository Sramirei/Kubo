# ADR 0011 — Instancias de servicio propias

Fecha: 2026-12-02. Decisión de implementación para alcance B1 autorizado.

Conservar detección externa de solo lectura y añadir gestor separado de instancias
creadas por Kubo. PostgreSQL usa binarios existentes con datadir/configuración
propios, supervisor con pipe y grupo privado; Apache/PHP reutiliza DomainManager
aisladamente. No servicio de sistema, shell, Docker, helper privilegiado ni adopción
por PID/puerto. Contraseña inicial PG por pipe; nunca persistida por este gestor.

Alternativas descartadas dentro del alcance de seguridad ya fijado: controlar
servicios XAMPP/PostgreSQL ajenos o ejecutar package managers privilegiados. El
catálogo se implementa después, sin simular una instalación mediante detección.

Estados y salud separados, registro versionado y arranque explícito. Cerrar Kubo
para sus procesos; otras apps conectadas a ellos pierden sesión/transacciones no
confirmadas. MySQL/MariaDB y pausa tienen adaptadores/diseño posteriores. Detalles:
[Diseño B1](../superpowers/specs/2026-12-02-managed-services-design.md).
