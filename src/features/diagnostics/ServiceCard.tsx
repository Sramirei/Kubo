import { Code2, Database, Server } from 'lucide-react';
import type { ServiceReport } from './types';
import { Tooltip } from '../../Tooltip';

export function ServiceCard({ service }: { service: ServiceReport }) {
  const Icon = service.kind === 'database' ? Database : service.kind === 'server' ? Server : Code2;
  const binaryLabel = { detected: 'Detectado', not_found: 'No encontrado', unknown: 'Sin verificar' }[service.binaryStatus];
  const portLabel = service.portStatus === 'open' ? 'abierto' : service.portStatus === 'closed' ? 'sin respuesta' : 'sin verificar';
  const healthLabel = service.healthStatus === 'accepting' ? 'Acepta conexiones'
    : service.healthStatus === 'rejecting' ? 'Rechaza conexiones'
    : service.healthStatus === 'not_responding' ? 'Sin respuesta en el puerto predeterminado'
    : service.kind === 'runtime' && service.version ? 'Runtime disponible' : 'Estado del servicio desconocido';
  return (
    <article className="service-card">
      <div className="service-top"><span className={`service-icon ${service.kind}`}><Icon size={23} aria-hidden="true" /></span>
        <span className={`badge ${service.binaryStatus === 'detected' ? 'detected' : ''}`}>{binaryLabel}</span></div>
      <h3>{service.name}</h3>
      <p className="version">{service.version ? `v${service.version}` : 'Versión sin verificar'}</p>
      {service.source && <p className="provider">{service.source}</p>}
      <div className="service-evidence">
        <span><span className="status-dot" />{healthLabel}</span>
        {service.port !== null && <span className={service.portStatus === 'open' ? 'port-open' : ''}>Puerto {service.port} {portLabel}</span>}
      </div>
      <details><Tooltip as="summary" content="Muestra la ruta del ejecutable, las comprobaciones realizadas y otras instalaciones detectadas."><span>Ver diagnóstico</span></Tooltip>
        <p>{service.executable ?? 'Sin ejecutable localizado en las rutas revisadas.'}</p>
        {service.diagnostic && <p>{service.diagnostic}</p>}
        {service.healthDetail && <p>{service.healthDetail}</p>}
        {service.installations.length > 1 && <><p>Otras instalaciones detectadas:</p><ul>{service.installations.slice(1).map(item => <li key={item.executable}>{item.source}: {item.executable}</li>)}</ul></>}
        <p>Instalación externa. Kubo no controla este proceso.</p>
      </details>
    </article>
  );
}
