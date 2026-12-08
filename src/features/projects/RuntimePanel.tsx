import { useEffect, useId, useState } from 'react';
import { runtimeClient } from './runtime';
import type { RuntimeClient, RuntimeInput, RuntimeInspection, RuntimePlan, RuntimeStatus } from './runtime';

const stateText: Record<RuntimeStatus['state'], string> = { stopped: 'Detenido', starting: 'Iniciando', ready: 'Disponible', stopping: 'Deteniendo', error: 'Error', uncertain: 'Estado sin confirmar' };
const message = (failure: unknown) => failure instanceof Error ? failure.message : String(failure);
export function RuntimePanel({ id, name, close, client = runtimeClient }: { id: string; name: string; close(): void; client?: RuntimeClient }) {
  const label = useId();
  const [inspection, setInspection] = useState<RuntimeInspection | null>(null);
  const [status, setStatus] = useState<RuntimeStatus | null>(null);
  const [input, setInput] = useState<RuntimeInput>({ script: '', providerId: '', port: 5173, proxy: null });
  const [plan, setPlan] = useState<RuntimePlan | null>(null);
  const [consent, setConsent] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const [logs, setLogs] = useState<string | null>(null);
  const [checked, setChecked] = useState(false);
  useEffect(() => {
    let current = true;
    void client.inspect(id).then(found => {
      if (!current) return;
      setInspection(found);
      setInput(previous => ({ ...previous, script: previous.script || found.scripts.find(script => script.supported)?.name || '', providerId: previous.providerId || found.providers[0]?.id || '' }));
    }).catch(failure => { if (current) setError(message(failure)); });
    void client.status(id).then(running => {
      if (!current) return;
      setStatus(running);
      if (running.recipe) setInput(running.recipe.input);
    }).catch(failure => { if (current) setError(message(failure)); });
    return () => { current = false; };
  }, [id, client]);
  useEffect(() => {
    if (busy || !status || !['starting', 'ready', 'stopping', 'uncertain'].includes(status.state)) return;
    let current = true;
    let pending = false;
    const timer = setInterval(() => {
      if (pending) return;
      pending = true;
      void client.status(id).then(next => { if (current) setStatus(next); })
        .catch(failure => { if (current) setError(message(failure)); })
        .finally(() => { pending = false; });
    }, 2000);
    return () => { current = false; clearInterval(timer); };
  }, [busy, status, client, id]);
  async function run(action: () => Promise<void>) {
    setBusy(true); setError('');
    try { await action(); } catch (failure) { setError(message(failure)); } finally { setBusy(false); }
  }
  function change(values: Partial<RuntimeInput>) { setInput(previous => ({ ...previous, ...values })); setPlan(null); setConsent(false); }
  const active = !!status && ['starting', 'ready', 'stopping', 'uncertain'].includes(status.state);
  const supported = !!inspection?.scripts.some(script => script.supported) && !!inspection.providers.length;
  const providerAvailable = !!inspection?.providers.some(provider => provider.id === input.providerId);
  const validPort = (port: number) => Number.isInteger(port) && port >= 1024 && port <= 65535;
  const samePort = !!input.proxy && input.proxy.port === input.port;
  const validProxy = !input.proxy || (/^([a-z0-9-]+\.)+(localhost|test)$/.test(input.proxy.domain) && validPort(input.proxy.port) && !samePort);
  return <section className="project-runtime" aria-labelledby={label}>
    <div className="projects-actions"><h4 id={label}>Entorno de {name}</h4><button type="button" onClick={close}>Cerrar entorno</button></div>
    {error && <p className="projects-error" role="alert">{error}</p>}
    {status && <p role="status">{stateText[status.state]}</p>}
    {status?.error && status.error !== error && <p role="alert" className="projects-error">{status.error}</p>}
    {!inspection && !error && <p role="status">Inspeccionando proyecto y proveedores…</p>}
    {inspection?.reason && <p>{inspection.reason}</p>}
    {supported && <div className="runtime-fields">
      <label>Script Vite<select disabled={busy || active} value={input.script} onChange={event => change({ script: event.target.value })}>{inspection?.scripts.map(script => <option key={script.name} value={script.name} disabled={!script.supported}>{script.name} · {script.command}{script.reason ? ` · ${script.reason}` : ''}</option>)}</select></label>
      <label>Proveedor Node/npm<select disabled={busy || active} value={providerAvailable ? input.providerId : ''} onChange={event => change({ providerId: event.target.value })}><option value="" disabled>Selecciona un proveedor disponible</option>{inspection?.providers.map(provider => <option key={provider.id} value={provider.id}>Node {provider.nodeVersion} · npm {provider.npmVersion} · {provider.node}</option>)}</select></label>
      <label>Puerto del proyecto<input type="number" min={1024} max={65535} required disabled={busy || active} value={input.port} onChange={event => change({ port: Number(event.target.value) })} /></label>
      <label className="runtime-consent runtime-publish"><input type="checkbox" checked={!!input.proxy} disabled={busy || active} onChange={event => change({ proxy: event.target.checked ? { domain: '', port: 8088 } : null })} />Publicar con un dominio de Kubo</label>
      {input.proxy && <>
        <label>Dominio autorizado<input placeholder="mi-app.localhost" maxLength={253} disabled={busy || active} value={input.proxy.domain} onChange={event => change({ proxy: { domain: event.target.value.trim().toLowerCase(), port: input.proxy!.port } })} /></label>
        <label>Puerto del dominio<input type="number" min={1024} max={65535} disabled={busy || active} value={input.proxy.port} onChange={event => change({ proxy: { domain: input.proxy!.domain, port: Number(event.target.value) } })} /></label>
      </>}
      {samePort && <p className="projects-error">El puerto del dominio debe ser distinto al del proyecto.</p>}
      <button type="button" disabled={busy || active || !validPort(input.port) || !validProxy || !input.script || !providerAvailable} onClick={() => void run(async () => { setPlan(await client.preview(id, input)); setConsent(false); })}>Revisar arranque</button>
    </div>}
    {plan && !active && <div className="runtime-review">
      <h4>Receta revisada</h4><pre>{plan.argv.join(' ')}</pre>
      <p>Node: <code>{plan.node}</code> · npm: <code>{plan.npm}</code></p>
      {plan.input.proxy && <p>Dominio autorizado: <code>{`${plan.input.proxy.domain}:${plan.input.proxy.port}`}</code>. Cuando el proyecto esté disponible, inicia ese dominio desde Dominios locales.</p>}
      <p>Archivos incluidos en la revisión:</p><ul>{plan.reviewedFiles.map(file => <li key={file}>{file}</li>)}</ul>
      <p>Se ejecutará código local del proyecto y sus dependencias. Esto no es un entorno aislado. Kubo no instala dependencias ni ejecuta el comando guardado como referencia.</p>
      <label className="runtime-consent"><input type="checkbox" checked={consent} disabled={busy} onChange={event => setConsent(event.target.checked)} />Permitir ejecutar el código de este proyecto con mis permisos</label>
      <button type="button" disabled={busy || !consent} onClick={() => void run(async () => { setStatus(await client.start(id, plan.input, plan.revision, consent)); setLogs(null); })}>Iniciar proyecto</button>
    </div>}
    {status?.state === 'uncertain' && <div className="runtime-review">
      <p>Si el equipo se apagó o el proceso se cerró a la fuerza, revisa que no quede nada en marcha y libera el entorno. Kubo no termina procesos que no controla.</p>
      <label className="runtime-consent"><input type="checkbox" checked={checked} disabled={busy} onChange={event => setChecked(event.target.checked)} />He comprobado que no queda ningún proceso de este proyecto en marcha</label>
      <button type="button" disabled={busy || !checked} onClick={() => void run(async () => { setStatus(await client.release(id, checked)); setChecked(false); })}>Liberar entorno</button>
    </div>}
    <div className="projects-actions">
      {active && <button type="button" disabled={busy || status?.state === 'stopping'} onClick={() => void run(async () => { setStatus(await client.stop(id)); })}>Detener proyecto</button>}
      {status?.state === 'ready' && status.recipe && <button type="button" disabled={busy} onClick={() => void run(async () => { const recipe = status.recipe!; setStatus(await client.stop(id)); setStatus(await client.start(id, recipe.input, recipe.revision, true)); })}>Reiniciar proyecto</button>}
      {status?.state === 'ready' && status.url && <><code>{status.url}</code><button type="button" disabled={busy} onClick={() => void run(() => client.open(id))}>Abrir proyecto</button></>}
      {status && <button type="button" disabled={busy} onClick={() => void run(async () => { setLogs(await client.logs(id)); })}>Ver logs</button>}
    </div>
    {busy && <p role="status">Procesando el entorno…</p>}
    {logs !== null && <pre className="runtime-logs" aria-label="Logs del proyecto">{logs || 'Sin salida reciente.'}</pre>}
  </section>;
}
