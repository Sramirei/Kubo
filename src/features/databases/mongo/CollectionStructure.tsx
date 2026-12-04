import { useEffect, useState } from 'react';
import { errorMessage } from '../client';
import { ConfirmationDialog } from '../ConfirmationDialog';
import type { Confirmation } from '../ConfirmationDialog';
import { Modal } from '../Controls';
import { namespace } from './client';
import type { AdminInput, CollectionDetails, MongoClient, Target } from './client';

export function CollectionStructure({ client, id, target, refresh, onBusy }: {
  client: MongoClient; id: string; target: Target; refresh(): void; onBusy(value: boolean): void;
}) {
  const [details, setDetails] = useState<CollectionDetails>();
  const [revision, setRevision] = useState(0);
  const [error, setError] = useState('');
  const [notice, setNotice] = useState('');
  const [busy, setBusy] = useState(false);
  const [editor, setEditor] = useState<'validator' | 'index' | 'rename'>();
  const [confirmation, setConfirmation] = useState<Confirmation | null>(null);
  const qualified = namespace(target);
  useEffect(() => {
    let visible = true;
    void client.describe(id, { database: target.database, collection: target.collection }).then(value => {
      if (visible) setDetails(value);
    }).catch(reason => { if (visible) setError(errorMessage(reason)); });
    return () => { visible = false; };
  }, [client, id, target.database, target.collection, revision]);

  useEffect(() => {
    onBusy(busy);
    return () => onBusy(false);
  }, [busy, onBusy]);

  async function apply(action: Omit<AdminInput, 'id' | 'target'>) {
    setBusy(true);
    setError('');
    setNotice('');
    try {
      await client.admin({ ...action, id, target });
      setNotice('Operación de estructura completada.');
      setEditor(undefined);
      if (action.action === 'renameCollection' || action.action === 'dropCollection') refresh();
      else setRevision(current => current + 1);
    } catch (reason) { setError(errorMessage(reason)); }
    finally { setBusy(false); }
  }

  function confirm(action: Omit<AdminInput, 'id' | 'target' | 'confirmation'>, message: string, phrase = qualified) {
    setConfirmation({
      message, required: phrase,
      resolve: confirmed => { if (confirmed) void apply({ ...action, confirmation: phrase }); },
    });
  }
  if (!details) return <p className={error ? 'db-error' : 'db-empty'} role={error ? 'alert' : 'status'}>{error || 'Cargando estructura…'}</p>;

  return <section className="mongo-structure" aria-label="Estructura MongoDB">
    {error && !editor && <p className="db-error" role="alert">{error}</p>}
    {notice && <p className="db-notice" role="status">{notice}</p>}
    {details.writable && <div className="db-operation-bar">
      <button type="button" disabled={busy} onClick={() => { setError(''); setEditor('rename'); }}>Renombrar colección</button>
      <button type="button" disabled={busy} onClick={() => confirm({ action: 'dropCollection' }, `Eliminar ${qualified}, sus documentos e índices.`)}>Eliminar colección</button>
    </div>}
    <div className="mongo-section">
      <header><h3>Validador</h3>{details.writable && <button type="button" disabled={busy} onClick={() => { setError(''); setEditor('validator'); }}>Editar validador</button>}</header>
      <p className="db-help">Nivel {details.validationLevel} · Acción {details.validationAction}</p>
      <pre tabIndex={0}>{details.validator}</pre>
    </div>
    <div className="mongo-section">
      <header><h3>Índices</h3>{details.writable && <button type="button" disabled={busy} onClick={() => { setError(''); setEditor('index'); }}>Nuevo índice</button>}</header>
      {!details.indexes.length && <p className="db-help">No hay índices visibles</p>}
      {details.indexes.map(index => <article key={index.name}>
        <div className="db-operation-bar">
          <strong>{index.name}</strong>
          {details.writable && index.name !== '_id_' && <button type="button" disabled={busy} onClick={() =>
            confirm({ action: 'dropIndex', name: index.name }, `Eliminar el índice ${index.name} de ${qualified}.`, index.name)}>Eliminar índice</button>}
        </div>
        <pre tabIndex={0}>{index.keys}</pre>
        <details><summary>Opciones del índice</summary><pre tabIndex={0}>{index.options}</pre></details>
      </article>)}
    </div>
    <details className="mongo-section"><summary>Opciones de la colección</summary><pre tabIndex={0}>{details.options}</pre></details>
    {editor && <StructureEditor kind={editor} qualified={qualified} details={details} busy={busy} error={error}
      close={() => { setEditor(undefined); setError(''); }}
      submit={value => {
        if (value.action === 'createIndex') { void apply(value); return; }
        if (value.action === 'renameCollection') {
          confirm(value, `Renombrar ${qualified} como ${target.database}.${value.name}.`);
        } else {
          confirm(value, `Aplicar el validador a las escrituras futuras de ${qualified}.`);
        }
      }}/>}
    {confirmation && <ConfirmationDialog value={confirmation} onClose={() => setConfirmation(null)}/>}
  </section>;
}

function StructureEditor({ kind, qualified, details, busy, error, close, submit }: {
  kind: 'validator' | 'index' | 'rename'; qualified: string; details: CollectionDetails;
  busy: boolean; error: string; close(): void;
  submit(value: Omit<AdminInput, 'id' | 'target' | 'confirmation'>): void;
}) {
  const [json, setJson] = useState(kind === 'validator' ? details.validator : '{}');
  const [name, setName] = useState('');
  const [level, setLevel] = useState(details.validationLevel);
  const [action, setAction] = useState(details.validationAction);
  const [unique, setUnique] = useState(false);
  const title = kind === 'validator' ? 'Editar validador' : kind === 'index' ? 'Crear índice' : 'Renombrar colección';

  return <Modal title={title} onClose={close} busy={busy}>
    <form onSubmit={event => {
      event.preventDefault();
      if (kind === 'validator') submit({ action: 'setValidator', json, validationLevel: level, validationAction: action });
      else if (kind === 'index') submit({ action: 'createIndex', json, name, unique });
      else submit({ action: 'renameCollection', name });
    }}>
      <p className="db-help">{qualified}</p>
      {error && <p className="db-error" role="alert">{error}</p>}
      <fieldset disabled={busy} className="db-form-grid mongo-fields">
        {kind !== 'validator' && <label>{kind === 'index' ? 'Nombre del índice' : 'Nuevo nombre'}<input value={name} onChange={event => setName(event.currentTarget.value)} required/></label>}
        {kind === 'index' && <label className="mongo-check"><input type="checkbox" checked={unique} onChange={event => setUnique(event.currentTarget.checked)}/> Único</label>}
        {kind === 'validator' && <>
          <label>Nivel<select value={level} onChange={event => setLevel(event.currentTarget.value)}><option value="strict">strict</option><option value="moderate">moderate</option><option value="off">off</option></select></label>
          <label>Acción<select value={action} onChange={event => setAction(event.currentTarget.value)}><option value="error">error</option><option value="warn">warn</option><option value="errorAndLog">errorAndLog</option></select></label>
        </>}
        {kind !== 'rename' && <label className="mongo-field-wide">{kind === 'index' ? 'Claves del índice (1 o -1)' : 'Validador Extended JSON'}
          <textarea rows={7} value={json} required spellCheck={false} onChange={event => setJson(event.currentTarget.value)}/></label>}
      </fieldset>
      <div className="db-form-actions">
        <button type="button" disabled={busy} onClick={close}>Cancelar</button><button className="db-primary" disabled={busy}>{busy ? 'Guardando…' : title}</button>
      </div>
    </form>
  </Modal>;
}
