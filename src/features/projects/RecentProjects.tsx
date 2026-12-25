import { useEffect, useState } from 'react';
import { isTauri } from '@tauri-apps/api/core';
import { ArrowRight, Folder } from 'lucide-react';
import { Tooltip } from '../../Tooltip';
import { projectsClient } from './client';
import type { ProjectsClient, ProjectView } from './client';
import './projects.css';

const SHOWN = 3;

/** Home summary. The registry appends new projects, so the last entries are the most recent ones. */
export function RecentProjects({ client = projectsClient, onOpen }: { client?: Pick<ProjectsClient, 'list'>; onOpen(): void }) {
  const available = client !== projectsClient || isTauri();
  const [projects, setProjects] = useState<ProjectView[] | null>(null);
  const [failure, setFailure] = useState('');
  useEffect(() => {
    if (!available) return;
    let current = true;
    void client.list().then(value => { if (current) setProjects(value); })
      .catch(reason => { if (current) setFailure(reason instanceof Error ? reason.message : String(reason)); });
    return () => { current = false; };
  }, [client, available]);
  const recent = projects?.slice(-SHOWN).reverse() ?? [];

  return <section className="panel recent-projects" aria-labelledby="recent-projects-title">
    <div className="panel-heading"><div className="panel-title"><Folder size={20} aria-hidden="true" /><h2 id="recent-projects-title">Proyectos recientes</h2>
      {!!projects?.length && <span className="count">{projects.length}</span>}</div>
      <Tooltip content="Abrir el registro de proyectos."><button className="text-button" onClick={onOpen}>Ver proyectos <ArrowRight size={15} aria-hidden="true" /></button></Tooltip></div>
    {!available ? <p>Los proyectos registrados se muestran en la aplicación de escritorio.</p>
      : failure ? <p role="alert" className="projects-error">No se pudieron leer los proyectos. {failure}</p>
      : !projects ? <p>Cargando proyectos…</p>
      : !recent.length ? <div className="empty-projects"><Folder size={30} strokeWidth={1.3} aria-hidden="true" /><p>Registra tus carpetas en Proyectos para crear dominios desde ellas.</p></div>
      : <ul className="recent-list">{recent.map(item => <li key={item.id}><h3>{item.name}</h3><p><code>{item.path}</code></p>
        {!item.available && <p>La carpeta no está disponible</p>}</li>)}</ul>}
  </section>;
}
