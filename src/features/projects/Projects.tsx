import { useEffect, useState } from 'react';
import { Folder, FolderOpen, Globe, Pencil, Plus, Trash2 } from 'lucide-react';
import { projectsClient } from './client';
import type { Project, ProjectsClient, ProjectView } from './client';
import './projects.css';
import { RuntimePanel } from './RuntimePanel';

const empty: Project = { id: '', name: '', path: '', technology: '', startCommand: '', notes: '' };
const message = (error: unknown) => error instanceof Error ? error.message : String(error);

export function Projects({ client = projectsClient, query = '', onDomain }: {
  client?: ProjectsClient; query?: string; onDomain(path: string): void;
}) {
  const [projects, setProjects] = useState<ProjectView[] | null>(null);
  const [draft, setDraft] = useState<Project | null>(null);
  const [removing, setRemoving] = useState<ProjectView | null>(null);
  const [error, setError] = useState('');
  const [loadError, setLoadError] = useState('');
  const [attempt, setAttempt] = useState(0);
  const [busy, setBusy] = useState(false);
  const [runtimeId, setRuntimeId] = useState<string | null>(null);
  useEffect(() => {
    let current = true;
    void client.list().then(value => { if (current) setProjects(value); })
      .catch(failure => { if (current) setLoadError(message(failure)); });
    return () => { current = false; };
  }, [client, attempt]);

  async function run(action: () => Promise<void>) {
    setBusy(true); setError('');
    try { await action(); } catch (failure) { setError(message(failure)); } finally { setBusy(false); }
  }
  const needle = query.trim().toLowerCase();
  const visible = (projects ?? []).filter(item => `${item.name} ${item.path} ${item.technology}`.toLowerCase().includes(needle));
  const change = (values: Partial<Project>) => setDraft(current => current && { ...current, ...values });

  return <section className="panel projects" aria-label="Proyectos registrados">
    <div className="panel-heading"><div className="panel-title"><Folder size={19} aria-hidden="true" /><h2>Proyectos registrados</h2></div>
      <button type="button" disabled={busy} onClick={() => { setError(''); setDraft(empty); }}><Plus size={15} aria-hidden="true" />Agregar proyecto</button></div>
    {error && <p role="alert" className="projects-error">{error}</p>}
    {draft && <form className="projects-form" aria-label={draft.id ? 'Editar proyecto' : 'Nuevo proyecto'} onSubmit={event => {
      event.preventDefault();
      void run(async () => { setProjects(await client.save(draft)); setDraft(null); });
    }}>
      <label>Nombre<input required maxLength={100} value={draft.name} onChange={event => change({ name: event.target.value })} /></label>
      <label>Carpeta<span className="projects-path"><input required value={draft.path} placeholder="/ruta/al/proyecto" onChange={event => change({ path: event.target.value })} />
        <button type="button" disabled={busy} onClick={() => void run(async () => { const path = await client.pickFolder(); if (path) change({ path }); })}><FolderOpen size={15} aria-hidden="true" />Elegir</button></span></label>
      <label>Tecnología<input maxLength={100} value={draft.technology} placeholder="Laravel, Angular, Spring Boot…" onChange={event => change({ technology: event.target.value })} /></label>
      <label>Comando de arranque<input maxLength={1000} value={draft.startCommand} placeholder="npm run dev" onChange={event => change({ startCommand: event.target.value })} /></label>
      <label>Notas<textarea maxLength={2000} value={draft.notes} onChange={event => change({ notes: event.target.value })} /></label>
      <p>Kubo guarda el comando como referencia y no lo ejecuta.</p>
      <div className="projects-actions"><button type="button" disabled={busy} onClick={() => setDraft(null)}>Cancelar</button><button disabled={busy}>Guardar proyecto</button></div>
    </form>}
    {!projects && loadError ? <div className="projects-unread"><p role="alert" className="projects-error">No se pudieron leer los proyectos. {loadError}</p>
      <button type="button" onClick={() => { setLoadError(''); setAttempt(value => value + 1); }}>Reintentar</button></div>
      : !projects ? <p role="status">Cargando proyectos…</p> : !projects.length ? <p className="projects-empty">Todavía no has agregado proyectos. Registrar una carpeta no modifica sus archivos.</p>
      : !visible.length ? <p>Ningún proyecto coincide con la búsqueda.</p> : <ul className="projects-list">{visible.map(item => <li key={item.id}>
        <div><h3>{item.name}</h3><p><code>{item.path}</code></p>
          <p>{item.available ? [item.technology, ...item.technologies.filter(value => value !== item.technology)].filter(Boolean).join(' · ') || 'Tecnología sin detectar' : 'La carpeta no está disponible'}</p>
          {item.startCommand && <p>Arranque: <code>{item.startCommand}</code></p>}{item.notes && <p>{item.notes}</p>}</div>
        <div className="projects-actions">
          <button type="button" disabled={!item.available} onClick={() => setRuntimeId(current => current === item.id ? null : item.id)}>Entorno</button>
          <button type="button" disabled={!item.available} onClick={() => onDomain(item.path)}><Globe size={14} aria-hidden="true" />Crear dominio</button>
          <button type="button" aria-label={`Editar ${item.name}`} onClick={() => { setError(''); setDraft({ id: item.id, name: item.name, path: item.path, technology: item.technology, startCommand: item.startCommand, notes: item.notes }); }}><Pencil size={14} aria-hidden="true" /></button>
          <button type="button" aria-label={`Quitar ${item.name}`} onClick={() => setRemoving(item)}><Trash2 size={14} aria-hidden="true" /></button>
        </div>
        {runtimeId === item.id && <RuntimePanel id={item.id} name={item.name} close={() => setRuntimeId(null)} />}
        {removing?.id === item.id && <div className="projects-confirm" role="group" aria-label={`Confirmar quitar ${item.name}`}>
          <span>Se quita solo del registro; la carpeta y sus archivos se conservan.</span>
          <button type="button" onClick={() => setRemoving(null)}>Cancelar</button>
          <button type="button" disabled={busy} onClick={() => void run(async () => { setProjects(await client.remove(item.id)); setRemoving(null); })}>Quitar del registro</button>
        </div>}
      </li>)}</ul>}
  </section>;
}
