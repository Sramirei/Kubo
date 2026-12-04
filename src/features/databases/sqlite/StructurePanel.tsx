import { useState } from 'react';
import { Modal } from '../Controls';
import { quoteIdentifier } from '../client';
import type { SqliteObject, SqliteStructure } from './client';

type DdlMode = 'createTable' | 'createView' | 'renameTable' | 'dropObject' | 'addColumn' | 'renameColumn' | 'dropColumn' | 'createIndex' | 'dropIndex' | 'dropTrigger';

const labels: Record<DdlMode, string> = {
  createTable: 'Crear tabla', createView: 'Crear vista', renameTable: 'Renombrar tabla', dropObject: 'Eliminar objeto',
  addColumn: 'Añadir columna', renameColumn: 'Renombrar columna', dropColumn: 'Eliminar columna',
  createIndex: 'Crear índice', dropIndex: 'Eliminar índice', dropTrigger: 'Eliminar trigger',
};

const qualified = (name: string) => `main.${quoteIdentifier(name)}`;

export function StructurePanel({ object, structure, writable, busy, onApply }: {
  object: SqliteObject | undefined;
  structure: SqliteStructure | undefined;
  writable: boolean;
  busy: boolean;
  onApply(sql: string): void;
}) {
  const [mode, setMode] = useState<DdlMode>();
  const [target, setTarget] = useState('');
  const table = object?.kind === 'table';
  return <div className="sqlite-structure">
    {writable && <div className="db-operation-bar">
      <button type="button" disabled={busy} onClick={() => setMode('createTable')}>Nueva tabla</button>
      <button type="button" disabled={busy} onClick={() => setMode('createView')}>Nueva vista</button>
      {table && <>
        <button type="button" disabled={busy} onClick={() => setMode('renameTable')}>Renombrar tabla</button>
        <button type="button" disabled={busy} onClick={() => setMode('addColumn')}>Añadir columna</button>
        <button type="button" disabled={busy} onClick={() => setMode('createIndex')}>Crear índice</button>
      </>}
      {object && <button type="button" disabled={busy} onClick={() => setMode('dropObject')}>Eliminar {object.kind === 'view' ? 'vista' : 'tabla'}</button>}
    </div>}
    {object && !structure && <p className="db-empty">Cargando estructura…</p>}
    {!object && <p className="db-empty">Selecciona una tabla o vista para consultar su estructura.</p>}
    {structure && <>
      <section>
        <h4>Columnas</h4>
        <div className="db-table-scroll">
          <table className="db-table">
            <thead><tr><th>Nombre</th><th>Tipo</th><th>Clave primaria</th><th>Nulabilidad</th><th>Predeterminado</th>{writable && table && <th>Acciones</th>}</tr></thead>
            <tbody>{structure.columns.map(column => <tr key={column.name}>
              <th scope="row">{column.name}{column.hidden !== 0 && <small>{column.hidden === 1 ? 'Oculta' : 'Generada'}</small>}</th>
              <td>{column.declaredType || 'Sin tipo declarado'}</td><td>{column.primaryKeyOrder || '—'}</td>
              <td>{column.notNull ? 'NOT NULL' : 'Admite NULL según restricciones'}</td><td>{column.defaultSql ?? '—'}</td>
              {writable && table && <td className="db-row-actions">
                <button type="button" disabled={busy} aria-label={`Renombrar columna ${column.name}`} onClick={() => setModeWithTarget('renameColumn', column.name)}>Renombrar</button>
                <button type="button" disabled={busy || column.primaryKeyOrder > 0} aria-label={`Eliminar columna ${column.name}`} onClick={() => setModeWithTarget('dropColumn', column.name)}>Eliminar</button>
              </td>}
            </tr>)}</tbody>
          </table>
        </div>
      </section>
      {structure.indexes.length > 0 && <section>
        <h4>Índices</h4>
        <ul className="sqlite-metadata">{structure.indexes.map(index => <li key={index.name}>
          <div><strong>{index.name}</strong> <small>{index.unique ? 'Único' : 'No único'}{index.partial && ' · Parcial'}</small>
            <small>{index.columns.filter(column => column.key).map(column =>
              `${column.name ?? (column.position === -1 ? 'rowid' : 'Expresión')}${column.descending ? ' DESC' : ''}${column.collation && column.collation !== 'BINARY' ? ` · ${column.collation}` : ''}`
            ).join(', ')}</small>
          </div>
          {writable && index.origin === 'c' && <button type="button" disabled={busy} aria-label={`Eliminar índice ${index.name}`} onClick={() => setModeWithTarget('dropIndex', index.name)}>Eliminar</button>}
        </li>)}</ul>
      </section>}
      {structure.foreignKeys.length > 0 && <section>
        <h4>Claves foráneas</h4>
        <ul className="sqlite-metadata">{structure.foreignKeys.map(key => <li key={`${key.id}-${key.order}`}>
          <div><strong>{key.sourceColumn} → {key.referenceTable}{key.referenceColumn && `.${key.referenceColumn}`}</strong>
            <small>ON UPDATE {key.onUpdate} · ON DELETE {key.onDelete}</small>
          </div>
        </li>)}</ul>
      </section>}
      {structure.triggers.length > 0 && <section>
        <h4>Triggers</h4>
        <ul className="sqlite-metadata">{structure.triggers.map(trigger => <li key={trigger.name}>
          <details><summary>{trigger.name}</summary><pre className="sqlite-value">{trigger.sql}</pre></details>
          {writable && <button type="button" disabled={busy} aria-label={`Eliminar trigger ${trigger.name}`} onClick={() => setModeWithTarget('dropTrigger', trigger.name)}>Eliminar</button>}
        </li>)}</ul>
      </section>}
      {structure.sql && <details className="sqlite-definition"><summary>Definición SQL</summary><pre className="sqlite-value">{structure.sql}</pre></details>}
    </>}
    {mode && <DdlDialog mode={mode} object={object} structure={structure} target={target} onClose={() => setMode(undefined)}
      onApply={sql => { setMode(undefined); onApply(sql); }} />}
  </div>;

  function setModeWithTarget(mode: DdlMode, name: string) {
    setTarget(name);
    setMode(mode);
  }
}

function DdlDialog({ mode, object, structure, target, onClose, onApply }: {
  mode: DdlMode;
  object: SqliteObject | undefined;
  structure: SqliteStructure | undefined;
  target: string;
  onClose(): void;
  onApply(sql: string): void;
}) {
  const [nameInput, setName] = useState('');
  const [definition, setDefinition] = useState('');
  const [indexColumns, setIndexColumns] = useState<string[]>([]);
  const [unique, setUnique] = useState(false);
  const name = nameInput.trim();
  const table = qualified(object?.name ?? '');
  const sql = ddlSql();
  const asksName = ['createTable', 'createView', 'renameTable', 'addColumn', 'renameColumn', 'createIndex'].includes(mode);
  const asksDefinition = mode === 'createTable' || mode === 'createView' || mode === 'addColumn';
  return <Modal title={labels[mode]} onClose={onClose}>
    <form className="sqlite-ddl-form" onSubmit={event => { event.preventDefault(); if (sql) onApply(sql); }}>
      {asksName && <label>Nombre<input value={nameInput} maxLength={1000} required onChange={event => setName(event.target.value)} /></label>}
      {asksDefinition && <label>{mode === 'createView' ? 'Consulta SELECT' : mode === 'createTable' ? 'Definiciones de columnas y restricciones' : 'Tipo y restricciones de la columna'}
        <textarea value={definition} required rows={4} onChange={event => setDefinition(event.target.value)} />
      </label>}
      {mode === 'createIndex' && <>
        <fieldset><legend>Columnas del índice</legend>
          {structure?.columns.map(column => <label className="sqlite-checkbox" key={column.name}>
            <input type="checkbox" checked={indexColumns.includes(column.name)}
              onChange={event => setIndexColumns(previous => event.target.checked ? [...previous, column.name] : previous.filter(name => name !== column.name))} />
            {column.name}{indexColumns.includes(column.name) && ` (${indexColumns.indexOf(column.name) + 1})`}
          </label>)}
        </fieldset>
        <label className="sqlite-checkbox"><input type="checkbox" checked={unique} onChange={event => setUnique(event.target.checked)} /> Índice único</label>
      </>}
      {sql && <pre className="sqlite-value" aria-label="Vista previa del SQL">{sql}</pre>}
      <div className="db-form-actions">
        <button type="button" onClick={onClose}>Cancelar</button>
        <button type="submit" disabled={!sql} className="db-primary">Revisar cambio</button>
      </div>
    </form>
  </Modal>;

  function ddlSql(): string | undefined {
    const columnDefinition = definition.trim();
    if (name.includes('\0') || columnDefinition.includes('\0')) return;
    switch (mode) {
      case 'createTable': return name && columnDefinition ? `CREATE TABLE ${qualified(name)} (\n${columnDefinition}\n);` : undefined;
      case 'createView': return name && columnDefinition ? `CREATE VIEW ${qualified(name)} AS ${columnDefinition.replace(/;\s*$/, '')};` : undefined;
      case 'renameTable': return name ? `ALTER TABLE ${table} RENAME TO ${quoteIdentifier(name)};` : undefined;
      case 'dropObject': return `DROP ${object?.kind === 'view' ? 'VIEW' : 'TABLE'} ${table};`;
      case 'addColumn': return name && columnDefinition ? `ALTER TABLE ${table} ADD COLUMN ${quoteIdentifier(name)} ${columnDefinition};` : undefined;
      case 'renameColumn': return name ? `ALTER TABLE ${table} RENAME COLUMN ${quoteIdentifier(target)} TO ${quoteIdentifier(name)};` : undefined;
      case 'dropColumn': return `ALTER TABLE ${table} DROP COLUMN ${quoteIdentifier(target)};`;
      case 'createIndex':
        return name && indexColumns.length && object
          ? `CREATE ${unique ? 'UNIQUE ' : ''}INDEX ${qualified(name)} ON ${quoteIdentifier(object.name)} (${indexColumns.map(quoteIdentifier).join(', ')});`
          : undefined;
      case 'dropIndex': return `DROP INDEX ${qualified(target)};`;
      case 'dropTrigger': return `DROP TRIGGER ${qualified(target)};`;
    }
  }
}
