import { useEffect, useId, useRef, useState } from 'react';
import type { ButtonHTMLAttributes, ReactNode } from 'react';
import { FolderOpen, Globe, Play, Plus, RefreshCw, Square, Trash2 } from 'lucide-react';
import { Tooltip } from '../../Tooltip';
import { domainsClient } from './client';
import { takeDomainDraft } from './draft';
import { PhpSettingsForm } from './PhpSettingsForm';
import type { DomainProvider, DomainsClient, DomainStatus, PhpSettings, ResolutionPlan } from './types';
import './domains.css';
function Action({ tip, children, ...props }: ButtonHTMLAttributes<HTMLButtonElement> & { tip: string }) {
  return <Tooltip content={tip}><button type="button" {...props}>{children}</button></Tooltip>;
}
function Dialog({ title, children, close, busy = false }: { title: string; children: ReactNode; close(): void; busy?: boolean }) {
  const ref = useRef<HTMLDialogElement>(null); const id = useId();
  useEffect(() => { const dialog = ref.current; dialog?.showModal(); return () => dialog?.close(); }, []);
  return <dialog className="domain-dialog" ref={ref} aria-labelledby={id} onCancel={event => { event.preventDefault(); if (!busy) close(); }}>
    <div className="domain-heading"><h2 id={id}>{title}</h2><Action tip="Cerrar" aria-label="Cerrar" disabled={busy} onClick={close}>×</Action></div>{children}
  </dialog>;
}
const errorText = (e: unknown) => e instanceof Error ? e.message : String(e);
function freePort(domains: DomainStatus[]) {
  let port = 8088;
  while (domains.some(d => d.config.port === port)) port += 1;
  return String(port);
}
export function DomainWorkspace({ client = domainsClient, query = '' }: { client?: DomainsClient; query?: string }) {
  const [domains, setDomains] = useState<DomainStatus[]>([]);
  const [providers, setProviders] = useState<DomainProvider[]>([]);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const [creating, setCreating] = useState(false);
  const [draft, setDraft] = useState({ domain: '', projectPath: '', port: '8088', providerId: '' });
  const [remove, setRemove] = useState<string | null>(null);
  const [plan, setPlan] = useState<ResolutionPlan | null>(null);
  const [php, setPhp] = useState<{ domain: string; saved: PhpSettings | null } | null>(null);
  const [logs, setLogs] = useState<{ domain: string; text: string } | null>(null);
  useEffect(() => {
    let disposed = false;
    async function load() {
      try {
        const [items, detected] = await Promise.all([client.list(), client.providers()]);
        if (disposed) return;
        setDomains(items); setProviders(detected); setError('');
        const folder = takeDomainDraft();
        const provider = detected.find(p => p.available);
        if (folder && provider) { setDraft({ domain: '', projectPath: folder, port: freePort(items), providerId: provider.id }); setCreating(true); }
        else if (folder) setError('Para crear el dominio se necesita Apache y PHP compatibles.');
      } catch (e) { if (!disposed) setError(errorText(e)); }
      finally { if (!disposed) setLoading(false); }
    }
    void load();
    return () => { disposed = true; };
  }, [client]);
  useEffect(() => {
    if (busy || loading || !domains.some(d => d.state === 'php_ready')) return;
    let disposed = false;
    const timer = setInterval(() => { void client.list().then(items => { if (!disposed) setDomains(items); }).catch(e => { if (!disposed) setError(errorText(e)); }); }, 4000);
    return () => { disposed = true; clearInterval(timer); };
  }, [busy, loading, client, domains]);
  async function run(action: () => Promise<void>) {
    setBusy(true); setError('');
    try { await action(); setDomains(await client.list()); }
    catch (e) { setError(errorText(e)); }
    finally { setBusy(false); }
  }
  const visible = domains.filter(d => `${d.config.domain} ${d.config.projectPath} ${d.config.port}`.toLowerCase().includes(query.toLowerCase().trim()));
  const usable = providers.filter(p => p.available);
  return <div className="domain-workspace">
    <section className="panel" aria-label="Dominios PHP">
      <div className="panel-heading"><div className="panel-title"><Globe size={19} aria-hidden="true" /><h2>Dominios PHP</h2><span className="count">{domains.length}</span></div><div className="group-actions">
        <Action tip="Actualizar dominios e instalaciones Apache/PHP" disabled={busy || loading} onClick={() => void run(async () => { setProviders(await client.providers()); })}><RefreshCw size={14} aria-hidden="true" />Actualizar</Action>
        <Action tip={usable.length ? 'Crear un dominio para una carpeta PHP existente' : 'Se necesita Apache y mod_php compatibles; revisa las instalaciones detectadas'} disabled={busy || loading || !usable.length} onClick={() => { setDraft({ domain: '', projectPath: '', port: freePort(domains), providerId: usable[0].id }); setCreating(true); }}><Plus size={15} aria-hidden="true" />Nuevo dominio</Action>
      </div></div>
      {error && <div className="domain-error" role="alert">{error}</div>}
      {busy && <p role="status">Procesando la acción…</p>}
      {loading ? <p role="status">Revisando dominios…</p> : !domains.length ? <div className="empty-projects"><Globe size={28} aria-hidden="true" /><h3>No hay dominios guardados</h3><p>Elige una carpeta PHP y un nombre como mi-app.localhost.</p></div> : !visible.length ? <p>No hay dominios que coincidan con la búsqueda.</p> : <div className="domain-list">{visible.map(d => <article className="domain-row" key={d.config.domain}>
        <div className="domain-info"><h3>{d.config.domain}</h3><p className="domain-path">{d.config.documentRoot}</p><div className="domain-meta"><span className={`badge ${d.state === 'php_ready' ? 'detected' : ''}`}>{d.state === 'php_ready' ? 'PHP listo' : d.state === 'error' ? 'Error al iniciar' : 'Detenido'}</span><span>HTTP · {d.config.port}</span><span>{d.resolution === 'browser_localhost' ? 'Resolución .localhost del navegador' : d.resolution === 'hosts_entry_present' ? 'Entrada local encontrada' : d.resolution === 'hosts_conflict' ? 'Conflicto de resolución' : 'Resolución pendiente'}</span></div>{d.state === 'php_ready' && <div><code>{d.url}</code><Action aria-label={`Abrir ${d.url}`} tip="Abrir el dominio validado en el navegador del sistema" disabled={busy||!['browser_localhost','hosts_entry_present'].includes(d.resolution)} onClick={()=>void run(()=>client.open(d.config.domain))}>Abrir en navegador</Action></div>}{d.error && <p className="domain-error" role="alert">{d.error}</p>}</div>
        <div className="domain-actions"><Action tip={d.state === 'php_ready' ? 'Detener únicamente el Apache iniciado por Kubo' : 'Validar configuración e iniciar Apache propio; ejecutar prueba PHP'} disabled={busy} onClick={() => void run(async () => { const result = d.state === 'php_ready' ? await client.stop(d.config.domain) : await client.start(d.config.domain); if (result.error) setError(result.error); })}>{d.state === 'php_ready' ? <Square size={13} aria-hidden="true" /> : <Play size={13} aria-hidden="true" />}{d.state === 'php_ready' ? 'Detener' : 'Iniciar'}</Action>
        <Action tip="Revisar la resolución del nombre y cambios propuestos del sistema" disabled={busy} onClick={() => void run(async () => { setPlan(await client.resolutionPlan(d.config.domain)); })}>Resolución</Action>
        <Action tip="Ajustar memoria, subidas, tiempo y errores de PHP en este dominio" disabled={busy} onClick={() => void run(async () => { setPhp({ domain: d.config.domain, saved: await client.phpSettings(d.config.domain) }); })}>PHP</Action>
        <Action tip="Ver la salida reciente del Apache de este dominio" disabled={busy} onClick={() => void run(async () => { setLogs({ domain: d.config.domain, text: await client.logs(d.config.domain) }); })}>Logs</Action>
        <Action tip={d.state === 'php_ready' ? 'Detén el dominio antes de eliminar su configuración' : 'Eliminar solo la configuración de Kubo; conservar el proyecto'} aria-label={`Eliminar configuración de ${d.config.domain}`} disabled={busy || d.state === 'php_ready'} onClick={() => setRemove(d.config.domain)}><Trash2 size={14} aria-hidden="true" /></Action></div>
      </article>)}</div>}
      {!loading && !usable.length && <p className="domain-note">No se encontró Apache con mod_php compatible. Instala o prepara un proveedor fuera de Kubo y vuelve a actualizar.</p>}
      {providers.filter(p => !p.available).map(p => <p className="domain-note" key={p.id}>{p.label}: {p.reason}</p>)}
      <p className="domain-note">Los dominios usan HTTP en un puerto local. Iniciar ejecuta el código PHP del proyecto. Las carpetas con public/index.php se publican desde public/.</p>
    </section>
    {creating && <Dialog title="Nuevo dominio PHP" close={() => setCreating(false)} busy={busy}><form className="domain-form" onSubmit={event => { event.preventDefault(); void run(async () => { await client.create({ ...draft, port: Number(draft.port) }); setCreating(false); }); }}>
      <label>Dominio<input autoFocus required placeholder="mi-app.localhost" value={draft.domain} onChange={e => setDraft({ ...draft, domain: e.target.value })} pattern="[A-Za-z0-9.-]+\.(localhost|test)" maxLength={253} /></label>
      <label>Carpeta del proyecto<div className="domain-path-field"><input required placeholder="/ruta/al/proyecto" value={draft.projectPath} onChange={e => setDraft({ ...draft, projectPath: e.target.value })} /><Action tip="Seleccionar una carpeta del equipo" disabled={busy} onClick={() => void run(async () => { const path = await client.pickProject(); if (path) setDraft(previous => ({ ...previous, projectPath: path })); })}><FolderOpen size={16} aria-hidden="true" />Elegir</Action></div></label>
      <div className="domain-fields"><label>Puerto<input type="number" required min={1024} max={65535} value={draft.port} onChange={e => setDraft({ ...draft, port: e.target.value })} /></label><label>Apache/PHP<select value={draft.providerId} onChange={e => setDraft({ ...draft, providerId: e.target.value })}>{usable.map(p => <option key={p.id} value={p.id}>{p.label}</option>)}</select></label></div>
      <p>.localhost funciona en navegadores compatibles sin editar el sistema. .test necesita una línea en /etc/hosts; podrás revisarla y aplicarla desde Resolución con autorización del sistema.</p>
      {error && <p className="domain-error" role="alert">{error}</p>}
      <div className="domain-form-actions"><button type="button" disabled={busy} onClick={() => setCreating(false)}>Cancelar</button><button disabled={busy}>Guardar dominio</button></div>
    </form></Dialog>}
    {remove && <Dialog title="Eliminar configuración" close={() => setRemove(null)} busy={busy}><p>Se eliminará la configuración de {remove} de Kubo. Los archivos del proyecto se conservan. Si añadiste una entrada del sistema manualmente, revierte solo su línea marcada.</p>{domains.some(d => d.config.domain === remove && d.resolution === 'hosts_entry_present') && <p className="domain-note">Este dominio todavía tiene una entrada en /etc/hosts. Para quitar la que aplicó Kubo, cancela y usa Resolución antes de eliminar.</p>}<div className="domain-form-actions"><button disabled={busy} onClick={() => setRemove(null)}>Cancelar</button><button disabled={busy} onClick={() => void run(async () => { await client.remove(remove); setRemove(null); })}>Eliminar configuración</button></div>{error && <p role="alert">{error}</p>}</Dialog>}
    {plan && <Dialog title={`Resolución de ${plan.domain}`} close={() => setPlan(null)} busy={busy}><p>{plan.instructions}</p>{plan.diff && <><h3>{plan.applied ? 'Aplicado por Kubo · cambio para revertir' : 'Cambio propuesto · no aplicado'}</h3><pre>{plan.diff}</pre><h3>Reversión</h3><pre>{plan.rollback}</pre></>}{error && <p className="domain-error" role="alert">{error}</p>}{busy && <p role="status">Esperando la autorización del sistema…</p>}{plan.action && <div className="domain-form-actions"><button type="button" disabled={busy} onClick={() => { const { domain, action, revision } = plan; if (action) void run(async () => { setPlan(await client.applyResolution(domain, action, revision)); }); }}>{plan.action === 'add' ? 'Aplicar resolución' : 'Quitar resolución'}</button></div>}</Dialog>}
    {php && <Dialog title={`PHP de ${php.domain}`} close={() => setPhp(null)} busy={busy}><PhpSettingsForm saved={php.saved} busy={busy} running={domains.some(d => d.config.domain === php.domain && d.state === 'php_ready')} save={settings => void run(async () => { await client.savePhpSettings(php.domain, settings); setPhp(null); })} />{error && <p className="domain-error" role="alert">{error}</p>}</Dialog>}
    {logs && <Dialog title={`Logs de ${logs.domain}`} close={() => setLogs(null)}><pre>{logs.text || 'No hay salida reciente. Inicia el dominio para obtener logs.'}</pre></Dialog>}
  </div>;
}
