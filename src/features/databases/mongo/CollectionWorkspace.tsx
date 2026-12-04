import { useEffect, useRef, useState } from 'react';
import { errorMessage } from '../client';
import { ConfirmationDialog } from '../ConfirmationDialog';
import type { Confirmation } from '../ConfirmationDialog';
import { Modal } from '../Controls';
import { QueryLibrary, recordExecution } from '../QueryLibrary';
import { CollectionStructure } from './CollectionStructure';
import { namespace } from './client';
import type { CollectionInfo, MongoClient, Page, Target, MutationInput } from './client';

export interface Draft {
  filter: string;
  projection: string;
  sort: string;
  pipeline: string;
  timeout: number;
  record: { action: 'insert' | 'duplicate' | 'replace'; text: string; original?: string } | null;
}
export const emptyDraft: Draft = { filter: '{}', projection: '{}', sort: '{}', pipeline: '[]', timeout: 15, record: null };
type Tab = 'documents' | 'aggregate' | 'structure';

export function CollectionWorkspace({ client, id, target, info, draft, patch, refresh, onBusy }: {
  client: MongoClient; id: string; target: Target; info: CollectionInfo;
  draft: Draft; patch(change: Partial<Draft>): void; refresh(): void; onBusy(value: boolean): void;
}) {
  const [tab, setTab] = useState<Tab>('documents');
  const [result, setResult] = useState<{ page: Page; offset: number; trail: number[]; tab: Tab }>();
  const [pending, setPending] = useState('');
  const [cancelRequested, setCancelRequested] = useState(false);
  const [error, setError] = useState('');
  const [notice, setNotice] = useState('');
  const [writing, setWriting] = useState(false);
  const [structureBusy, setStructureBusy] = useState(false);
  const [confirmation, setConfirmation] = useState<Confirmation | null>(null);
  const operation = useRef('');
  const live = useRef(true);
  const label = namespace(target);

  useEffect(() => {
    live.current = true;
    return () => {
      live.current = false;
      if (operation.current) void client.cancel(id, operation.current).catch(() => undefined);
    };
  }, [client, id]);

  useEffect(() => {
    onBusy(!!pending || writing || structureBusy);
    return () => onBusy(false);
  }, [onBusy, pending, writing, structureBusy]);

  function choose(next: Tab) {
    setTab(next);
    setError('');
    setNotice('');
  }
  function queryEdited(change: Partial<Draft>) {
    if (result?.tab === tab) setResult(undefined);
    patch(change);
  }
  async function execute(offset = 0, trail: number[] = [], afterWrite = false) {
    if (operation.current || (writing && !afterWrite)) return;
    const token = crypto.randomUUID();
    const started = Date.now();
    operation.current = token;
    setPending(token);
    setCancelRequested(false);
    setError('');
    if (!afterWrite) setNotice('');
    const input = { id, target, operationId: token, offset, limit: 20, timeoutSeconds: draft.timeout };
    try {
      const page = await (tab === 'aggregate'
        ? client.aggregate({ ...input, pipeline: draft.pipeline })
        : client.find({ ...input, filter: draft.filter, projection: draft.projection, sort: draft.sort }));
      if (live.current && operation.current === token) setResult({ page, offset, trail, tab });
      if (tab === 'aggregate') void recordExecution('mongodb', page.elapsedMs, true, page.documents.length).catch(() => undefined);
    } catch (reason) {
      if (live.current && operation.current === token) setError(errorMessage(reason));
      if (tab === 'aggregate') void recordExecution('mongodb', Date.now() - started, false, 0).catch(() => undefined);
    } finally {
      if (operation.current === token) {
        operation.current = '';
        if (live.current) setPending('');
      }
    }
  }
  async function cancel() {
    if (!pending) return;
    setCancelRequested(true);
    try { await client.cancel(id, pending); }
    catch (reason) {
      if (operation.current === pending) {
        setError(errorMessage(reason));
        setCancelRequested(false);
      }
    }
  }
  async function write(change: Omit<MutationInput, 'id' | 'target'>) {
    if (writing || pending) return;
    setWriting(true);
    setError('');
    setNotice('');
    try {
      const outcome = await client.mutate({ ...change, target, id });
      if (!live.current) return;
      setNotice(outcome.affected === 0 ? 'El documento ya contenía los mismos valores.' : 'Documento guardado.');
      if (change.action === 'delete') setNotice('Documento eliminado.');
      patch({ record: null });
      if (tab === 'documents') await execute(0, [], true);
    } catch (reason) { if (live.current) setError(errorMessage(reason)); }
    finally { if (live.current) setWriting(false); }
  }

  function modify(record: Draft['record']) {
    if (draft.record) {
      setConfirmation({
        message: `Descartar la edición pendiente en ${label}.`,
        resolve: confirmed => { if (confirmed) patch({ record }); },
      });
    } else {
      patch({ record });
    }
  }
  function remove(original: string) {
    setConfirmation({
      message: `Eliminar el documento seleccionado de ${label}.`,
      required: label,
      resolve: confirmed => { if (confirmed) void write({ action: 'delete', original, confirmation: label }); },
    });
  }

  const page = result?.tab === tab ? result.page : undefined;
  const offset = result?.tab === tab ? result.offset : 0;
  const trail = result?.tab === tab ? result.trail : [];
  const disabled = !!pending || writing;
  const tabs: { id: Tab; label: string }[] = [
    { id: 'documents', label: 'Documentos' },
    { id: 'aggregate', label: 'Agregación' },
    { id: 'structure', label: 'Estructura' },
  ];

  return <>
    <header className="db-pane-heading"><h2>{label}</h2>{!info.writable && <small>Solo inspección</small>}</header>
    <nav className="db-tabs" aria-label="Secciones de la colección" role="tablist">
      {tabs.map(item => <button type="button" key={item.id} aria-selected={tab === item.id} role="tab"
        disabled={disabled} onClick={() => choose(item.id)}>{item.label}</button>)}
    </nav>
    {error && <p role="alert" className="db-error">{error}</p>}
    {notice && <p role="status" className="db-notice">{notice}</p>}
    {tab === 'structure'
      ? <CollectionStructure client={client} id={id} target={target} refresh={refresh} onBusy={setStructureBusy}/>
      : <section>
        <form className="mongo-query" onSubmit={event => { event.preventDefault(); void execute(); }}>
          {tab === 'documents' ? <div className="mongo-find-fields">
            <label>Filtro<textarea rows={3} value={draft.filter} disabled={disabled} spellCheck={false} onChange={event => queryEdited({ filter: event.currentTarget.value })}/></label>
            <label>Proyección<textarea rows={3} value={draft.projection} disabled={disabled} spellCheck={false} onChange={event => queryEdited({ projection: event.currentTarget.value })}/></label>
            <label>Orden<textarea rows={3} value={draft.sort} disabled={disabled} spellCheck={false} onChange={event => queryEdited({ sort: event.currentTarget.value })}/></label>
          </div> : <label className="mongo-pipeline">Pipeline de agregación<textarea rows={7} value={draft.pipeline} disabled={disabled} spellCheck={false} onChange={event => queryEdited({ pipeline: event.currentTarget.value })}/></label>}
          <div className="db-operation-bar mongo-query-actions">
            <label>Tiempo máximo (s)<input type="number" min={1} max={120} value={draft.timeout || ''} disabled={disabled} required
              onChange={event => patch({ timeout: Number(event.currentTarget.value) })}/></label>
            {pending
              ? <button type="button" disabled={cancelRequested} onClick={() => void cancel()}>{cancelRequested ? 'Cancelando…' : 'Cancelar consulta'}</button>
              : <button className="db-primary" disabled={disabled}>{tab === 'aggregate' ? 'Ejecutar agregación' : 'Consultar documentos'}</button>}
            {tab === 'documents' && info.writable && <button type="button" disabled={disabled} onClick={() => modify({ action: 'insert', text: '{}' })}>Nuevo documento</button>}
          </div>
        </form>
        {tab === 'aggregate' && <QueryLibrary engine="mongodb" query={draft.pipeline} blocked={disabled} onUse={pipeline => queryEdited({ pipeline })}/>}
        {tab === 'documents' && draft.record && <Modal title={draft.record.action === 'replace' ? 'Editar documento' : draft.record.action === 'duplicate' ? 'Duplicar documento' : 'Nuevo documento'} busy={writing}
          onClose={() => patch({ record: null })}>
          <form onSubmit={event => {
            event.preventDefault();
            if (draft.record) void write({ action: draft.record.action, document: draft.record.text, original: draft.record.original });
          }}>
            <p className="db-help">{label}{draft.record.action === 'duplicate' ? '. MongoDB asignará un _id nuevo.' : ''}</p>
            {error && <p className="db-error" role="alert">{error}</p>}
            <label className="mongo-pipeline">Documento Extended JSON<textarea rows={12} spellCheck={false} disabled={writing} required value={draft.record.text}
              onChange={event => {
                if (draft.record) patch({ record: { ...draft.record, text: event.currentTarget.value } });
              }}/></label>
            <div className="db-form-actions"><button type="button" disabled={writing} onClick={() => patch({ record: null })}>Descartar</button>
              <button className="db-primary" disabled={writing || !info.writable || !draft.record.text.trim()}>{writing ? 'Guardando…' : 'Guardar documento'}</button></div>
          </form>
        </Modal>}
        {pending && <p className="db-help" role="status">Consultando {label}…</p>}
        {page && <div aria-label="Resultados de MongoDB">
          {page.documents.length === 0 && <p className="db-empty">La consulta no devolvió documentos.</p>}
          <ul className="mongo-results">
            {page.documents.map((item, index) => <li key={offset + index}>
              <pre tabIndex={0} aria-label={`Documento ${offset + index + 1}`}>{item.json}</pre>
              {item.oversized && <p className="db-help">Documento demasiado grande para el panel. Usa exportación o respaldo para leerlo completo.</p>}
              {info.writable && item.editable && <div className="db-operation-bar">
                <button type="button" disabled={disabled} aria-label={`Editar documento ${offset + index + 1}`} onClick={() => modify({ action: 'replace', text: item.json, original: item.json })}>Editar</button>
                <button type="button" disabled={disabled} aria-label={`Duplicar documento ${offset + index + 1}`} onClick={() => modify({ action: 'duplicate', text: item.json })}>Duplicar</button>
                <button type="button" disabled={disabled} aria-label={`Eliminar documento ${offset + index + 1}`} onClick={() => remove(item.json)}>Eliminar</button>
              </div>}
            </li>)}
          </ul>
          <div className="db-pagination">
            <span>{page.documents.length} documentos · {page.elapsedMs} ms</span>
            <button type="button" disabled={!trail.length || disabled} onClick={() => void execute(trail.at(-1) ?? 0, trail.slice(0, -1))}>Anterior</button>
            <button type="button" disabled={page.nextOffset === null || disabled} onClick={() => {
              if (page.nextOffset !== null) void execute(page.nextOffset, [...trail, offset]);
            }}>Siguiente</button>
          </div>
        </div>}
      </section>}
    {confirmation && <ConfirmationDialog value={confirmation} onClose={() => setConfirmation(null)}/>}
  </>;
}
