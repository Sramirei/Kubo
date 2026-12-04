import { useEffect, useState } from 'react';
import { errorMessage } from '../client';
import { Modal } from '../Controls';
import { active, namespace } from './client';
import type { MongoClient, Target, TransferInput, TransferJob, TransferKind } from './client';

const descriptions: Record<TransferJob['phase'], string> = {
  running: 'En curso', publishing: 'Publicando destino', complete: 'Completada',
  cancelled: 'Cancelada', failed: 'Falló',
};
const names: Record<TransferKind, string> = {
  export: 'Exportar JSONL', import: 'Importar JSONL', backup: 'Respaldar BSON', restore: 'Restaurar BSON',
};
type Incoming = { kind: 'import' | 'restore'; scope: 'collection' | 'database' };

export function TransferPanel({ client, id, database, target, writable, job, onJob, onRefresh, onBusy }: {
  client: MongoClient; id: string; database: string; target?: Target; writable: boolean;
  job: TransferJob | null; onJob(value: TransferJob): void; onRefresh(): void; onBusy(value: boolean): void;
}) {
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);
  const [incoming, setIncoming] = useState<Incoming | null>(null);
  const [cancelling, setCancelling] = useState(false);
  const activeJob = job && active(job) ? job.id : '';

  useEffect(() => {
    if (!activeJob) return;
    let live = true;
    let handle: ReturnType<typeof setTimeout>;
    async function status() {
      try {
        const next = await client.transferStatus(id, activeJob);
        if (!live) return;
        onJob(next);
        if (active(next)) handle = setTimeout(status, 500);
        else {
          setCancelling(false);
          if (next.phase === 'complete' && (next.kind === 'import' || next.kind === 'restore')) onRefresh();
        }
      } catch (reason) {
        if (!live) return;
        setError(errorMessage(reason));
        handle = setTimeout(status, 1500);
      }
    }
    handle = setTimeout(status, 350);
    return () => { live = false; clearTimeout(handle); };
  }, [client, id, activeJob, onJob, onRefresh]);

  useEffect(() => {
    onBusy(busy);
    return () => onBusy(false);
  }, [busy, onBusy]);

  async function begin(input: Omit<TransferInput, 'id'>) {
    setBusy(true);
    setError('');
    try {
      const started = await client.startTransfer({ id, ...input });
      if (started) onJob(started);
      setIncoming(null);
    } catch (reason) { setError(errorMessage(reason)); }
    finally { setBusy(false); }
  }
  async function cancel() {
    if (!job) return;
    setCancelling(true);
    setError('');
    try { await client.cancel(id, job.id); }
    catch (reason) { setError(errorMessage(reason)); setCancelling(false); }
  }
  const blocked = busy || !!activeJob;
  const system = ['admin', 'config', 'local'].includes(database.toLowerCase());

  return <details className="db-operations mongo-transfers">
    <summary>Importación y respaldos</summary>
    <div className="db-operation-bar">
      {target && <button type="button" disabled={blocked} onClick={() => void begin({ kind: 'export', target })}>Exportar colección JSONL</button>}
      {target && writable && <button type="button" disabled={blocked} onClick={() => void begin({ kind: 'backup', target })}>Respaldar colección BSON</button>}
      {database && !system && <button type="button" disabled={blocked} onClick={() => void begin({ kind: 'backup', scope: 'database', target: { database, collection: '' } })}>Respaldar base BSON</button>}
      <button type="button" disabled={blocked} onClick={() => { setError(''); setIncoming({ kind: 'import', scope: 'collection' }); }}>Importar JSONL a colección nueva</button>
      <button type="button" disabled={blocked} onClick={() => { setError(''); setIncoming({ kind: 'restore', scope: 'collection' }); }}>Restaurar colección</button>
      <button type="button" disabled={blocked} onClick={() => { setError(''); setIncoming({ kind: 'restore', scope: 'database' }); }}>Restaurar base</button>
    </div>
    <p className="db-help">Pausa las escrituras externas antes de respaldar para que datos e índices correspondan al mismo estado.</p>
    {error && !incoming && <p className="db-error" role="alert">{error}</p>}
    {job && <div className="mongo-transfer-status">
      <output>{names[job.kind]} · {namespace(job.target)} · {descriptions[job.phase]} · {job.documents.toLocaleString()} documentos · {job.bytes.toLocaleString()} bytes</output>
      {job.error && <p role="alert" className="db-error">{job.error}</p>}
      {job.phase === 'running' && <button type="button" disabled={cancelling} onClick={() => void cancel()}>
        {cancelling ? 'Cancelación solicitada' : 'Cancelar transferencia'}
      </button>}
    </div>}
    {incoming && <TransferDialog request={incoming} initialDb={system ? '' : database} busy={busy} error={error}
      close={() => { setIncoming(null); setError(''); }}
      launch={(destination, confirmation) => void begin({ kind: incoming.kind, scope: incoming.scope, target: destination, confirmation })}/>}
  </details>;
}

function TransferDialog({ request, initialDb, busy, error, close, launch }: {
  request: Incoming; initialDb: string; busy: boolean; error: string;
  close(): void; launch(target: Target, confirmation: string): void;
}) {
  const [database, setDatabase] = useState(request.scope === 'database' ? '' : initialDb);
  const [collection, setCollection] = useState('');
  const [confirmation, setConfirmation] = useState('');
  const target = { database: database.trim(), collection };
  const phrase = namespace(target);
  const valid = !!target.database && (request.scope === 'database' || !!collection) && phrase === confirmation;
  return <Modal title={names[request.kind]} onClose={close} busy={busy}>
    <form onSubmit={event => { event.preventDefault(); if (valid && !busy) launch(target, confirmation); }}>
      <p className="db-help">{request.scope === 'database'
        ? 'Usa el nombre de una base nueva. Si se interrumpe la publicación, revisa las colecciones que alcanzaron a restaurarse.'
        : 'Usa el nombre de una colección nueva para conservar las colecciones existentes.'}</p>
      <fieldset className="db-form-grid mongo-fields" disabled={busy}>
        <label>{request.scope === 'database' ? 'Base nueva' : 'Base de destino'}<input value={database} onChange={event => setDatabase(event.currentTarget.value)} required/></label>
        {request.scope === 'collection' && <label>Colección nueva<input value={collection} onChange={event => setCollection(event.currentTarget.value)} required/></label>}
        <label className="mongo-field-wide">Escribe {phrase || 'el destino'} para confirmar<input value={confirmation} onChange={event => setConfirmation(event.currentTarget.value)} autoComplete="off" required/></label>
      </fieldset>
      {error && <p className="db-error" role="alert">{error}</p>}
      <div className="db-form-actions">
        <button type="button" onClick={close} disabled={busy}>Cancelar</button>
        <button className="db-primary" disabled={busy || !valid}>Seleccionar archivo</button>
      </div>
    </form>
  </Modal>;
}
