import { useEffect, useState } from 'react';
import { FolderOpen } from 'lucide-react';
import { Tooltip } from '../../Tooltip';
import type { ProjectsClient, ProjectView } from '../projects/client';
import type { RuntimeClient, RuntimeStatus } from '../projects/runtime';
import type { SiteDraft, SiteKind } from './site';
import type { DomainProvider } from './types';

const message = (failure: unknown) => failure instanceof Error ? failure.message : String(failure);

export function SiteFields({ draft, change, providers, projects, runtime, busy, pick }: {
  draft: SiteDraft;
  change(update: (previous: SiteDraft) => SiteDraft): void;
  providers: DomainProvider[];
  projects: Pick<ProjectsClient, 'list'>;
  runtime: Pick<RuntimeClient, 'status'>;
  busy: boolean;
  pick(): void;
}) {
  const set = (values: Partial<SiteDraft>) => change(previous => ({ ...previous, ...values }));
  const forKind = (kind: SiteKind) => kind === 'php' ? providers.filter(p => p.available) : providers;
  const offered = forKind(draft.kind);
  function changeKind(kind: SiteKind) {
    const next = forKind(kind);
    change(previous => ({
      ...previous, kind, projectId: '',
      projectPath: previous.kind === 'proxy' ? '' : previous.projectPath,
      providerId: next.some(p => p.id === previous.providerId) ? previous.providerId : next[0]?.id ?? previous.providerId,
    }));
  }
  const folder = draft.kind === 'static' ? 'Carpeta compilada' : 'Carpeta del proyecto';
  return <>
    <label>Tipo de sitio<select value={draft.kind} onChange={e => changeKind(e.target.value as SiteKind)}>
      <option value="php" disabled={!forKind('php').length}>PHP</option>
      <option value="static">Sitio estático</option>
      <option value="proxy">Proxy a un proyecto</option>
    </select></label>
    {draft.kind === 'proxy' ? <ProxyFields draft={draft} change={change} projects={projects} runtime={runtime} />
      : <div className="domain-path-label"><label htmlFor="domain-folder">{folder}</label><div className="domain-path-field"><input id="domain-folder" required placeholder="/ruta/al/proyecto" value={draft.projectPath} onChange={e => set({ projectPath: e.target.value })} />
        <Tooltip content="Seleccionar una carpeta del equipo"><button type="button" disabled={busy} onClick={pick}><FolderOpen size={16} aria-hidden="true" />Elegir</button></Tooltip></div></div>}
    {draft.kind === 'static' && <label className="domain-check"><input type="checkbox" checked={draft.spa} onChange={e => set({ spa: e.target.checked })} />Es una SPA: servir index.html en rutas desconocidas</label>}
    <div className="domain-fields"><label>Puerto<input type="number" required min={1024} max={65535} value={draft.port} onChange={e => set({ port: e.target.value })} /></label>
      <label>{draft.kind === 'php' ? 'Apache/PHP' : 'Apache'}<select value={draft.providerId} onChange={e => set({ providerId: e.target.value })}>
        {!offered.some(p => p.id === draft.providerId) && <option value={draft.providerId}>Proveedor actual (no disponible)</option>}
        {offered.map(p => <option key={p.id} value={p.id}>{p.label}</option>)}
      </select></label></div>
  </>;
}

function ProxyFields({ draft, change, projects, runtime }: {
  draft: SiteDraft;
  change(update: (previous: SiteDraft) => SiteDraft): void;
  projects: Pick<ProjectsClient, 'list'>;
  runtime: Pick<RuntimeClient, 'status'>;
}) {
  const [registered, setRegistered] = useState<ProjectView[] | null>(null);
  const [status, setStatus] = useState<RuntimeStatus | null>(null);
  const [error, setError] = useState('');
  const id = draft.projectId;
  useEffect(() => {
    let current = true;
    void projects.list().then(items => { if (current) setRegistered(items); })
      .catch(failure => { if (current) setError(message(failure)); });
    return () => { current = false; };
  }, [projects]);
  useEffect(() => {
    if (!id) return;
    let current = true;
    void runtime.status(id).then(found => {
      if (!current) return;
      setStatus(found); setError('');
      const proxy = found.recipe?.input.proxy;
      // Solo completa un formulario sin nombre; nunca reemplaza lo escrito.
      if (proxy) change(previous => previous.domain ? previous : { ...previous, domain: proxy.domain, port: String(proxy.port) });
    }).catch(failure => { if (current) setError(message(failure)); });
    return () => { current = false; };
    // `change` solo escribe el borrador y no debe repetir la consulta.
  }, [id, runtime]); // eslint-disable-line react-hooks/exhaustive-deps
  return <>
    <label>Proyecto registrado<select required value={id} onChange={e => {
      const projectId = e.target.value;
      change(previous => ({ ...previous, projectId, projectPath: registered?.find(p => p.id === projectId)?.path ?? '' }));
    }}>
      <option value="">Selecciona un proyecto</option>
      {id && !registered?.some(p => p.id === id) && <option value={id}>Proyecto actual (no registrado)</option>}
      {registered?.map(p => <option key={p.id} value={p.id} disabled={!p.available}>{p.name}{p.available ? '' : ' · carpeta no disponible'}</option>)}
    </select></label>
    {registered?.length === 0 && <p className="domain-note">Registra primero el proyecto en Proyectos.</p>}
    {error && <p className="domain-error" role="alert">{error}</p>}
    {id && status?.projectId === id && <p role="status">{recipeHint(status, draft)}</p>}
  </>;
}

function recipeHint(status: RuntimeStatus, draft: SiteDraft) {
  const domain = draft.domain.trim().toLowerCase();
  const proxy = status.recipe?.input.proxy;
  const matches = proxy?.domain === domain && proxy.port === Number(draft.port);
  if (status.state === 'ready' && matches) return 'El proyecto está disponible y autoriza este dominio.';
  if (status.state === 'ready') return `El proyecto está en marcha, pero su receta no autoriza ${domain || 'este dominio'}:${draft.port}. Detenlo y revísalo de nuevo en Proyectos.`;
  return `Puedes guardar ya. Antes de iniciar el dominio, abre el entorno en Proyectos, activa «Publicar con un dominio de Kubo» con ${domain || 'tu dominio'} y el puerto ${draft.port}, e inicia el proyecto.`;
}
