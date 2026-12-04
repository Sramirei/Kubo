import { Tooltip } from '../../Tooltip';
import { useCallback, useEffect, useRef, useState } from 'react';
import type { ColumnInfo, TableRef, TableInfo } from './types';
import { ColumnAlterForm } from './ColumnAlterForm';
import { ConstraintEditor, constraintTarget } from './ConstraintEditor';
import type { ConstraintDefinition } from './ConstraintEditor';

export type VisualTypeKind = 'smallint' | 'integer' | 'bigint' | 'text' | 'varchar' | 'numeric' | 'boolean' | 'uuid' | 'jsonb' | 'date' | 'timestamp' | 'timestamptz' | 'bytea' | 'real' | 'doublePrecision';
export interface VisualType { kind: VisualTypeKind; length?: number | null; precision?: number | null; scale?: number | null }
export interface ColumnDefinition { name: string; dataType: VisualType; nullable: boolean; identity: boolean; primaryKey: boolean }
export type ColumnDefault = { kind: 'literal'; value: string } | { kind: 'null' | 'currentDate' | 'currentTimestamp' };
export type StructureAction =
  | { kind: 'addConstraint'; constraint: ConstraintDefinition }
  | { kind: 'replaceConstraint'; name: string; constraint: ConstraintDefinition }
  | { kind: 'renameConstraint'; name: string; newName: string }
  | { kind: 'validateConstraint' | 'dropConstraint'; name: string }
  | { kind: 'addColumn'; column: ColumnDefinition }
  | { kind: 'renameColumn'; name: string; newName: string }
  | { kind: 'dropColumn'; name: string }
  | { kind: 'setNullable'; name: string; nullable: boolean }
  | { kind: 'setColumnType'; name: string; dataType: VisualType }
  | { kind: 'setColumnDefault'; name: string; value: ColumnDefault }
  | { kind: 'dropColumnDefault'; name: string }
  | { kind: 'createIndex'; name: string; columns: string[]; unique: boolean }
  | { kind: 'dropIndex'; name: string }
  | { kind: 'createTable'; columns: ColumnDefinition[] }
  | { kind: 'createSchema' };
export interface StructureInput { connectionId: string; table: TableRef; action: StructureAction; confirmation?: string }
export interface IndexInfo { name: string; definition: string; unique: boolean; primary: boolean; valid: boolean; constraintBacked: boolean }
export interface ConstraintInfo { name: string; kind: string; definition: string; schema: string; table: string; referencedSchema: string | null; referencedTable: string | null; validated: boolean }
export interface StructureCatalog { columns: ColumnInfo[]; indexes: IndexInfo[]; constraints: ConstraintInfo[]; editable: boolean }
export interface StructureEditorProps {
  connectionId: string;
  table: TableRef;
  tables?: TableInfo[];
  busy?: boolean;
  onDescribe(id: string, table: TableRef): Promise<StructureCatalog>;
  onMutate(input: StructureInput): Promise<void>;
  confirm(message: string, required: string): Promise<boolean>;
  onChanged?(): void | Promise<void>;
}
const kinds: VisualTypeKind[] = ['smallint', 'integer', 'bigint', 'text', 'varchar', 'numeric', 'boolean', 'uuid', 'jsonb', 'date', 'timestamp', 'timestamptz', 'bytea', 'real', 'doublePrecision'];
const validName = (value: string) => !!value.trim() && !value.includes('\0') && new TextEncoder().encode(value).length <= 63;
const blankColumn = (): ColumnDefinition => ({ name: '', dataType: { kind: 'text' }, nullable: true, identity: false, primaryKey: false });
const errorText = (error: unknown) => typeof error === 'string' ? error : 'No se pudo completar la operación de estructura.';
function validColumn(column: ColumnDefinition): boolean {
  const type = column.dataType;
  return validName(column.name)
    && (type.length == null || (Number.isInteger(type.length) && type.length >= 1 && type.length <= 10485760))
    && (type.precision == null || (Number.isInteger(type.precision) && type.precision >= 1 && type.precision <= 1000))
    && (type.scale == null || (Number.isInteger(type.scale) && type.scale >= 0 && type.precision != null && type.scale <= type.precision));
}
function ColumnFields({ value, onChange, disabled }: { value: ColumnDefinition; onChange(value: ColumnDefinition): void; disabled: boolean }) {
  const integer = ['smallint', 'integer', 'bigint'].includes(value.dataType.kind);
  const numeric = (value: string) => value === '' ? null : Number(value);
  return <fieldset disabled={disabled} className="db-form-grid"><legend>Definición de columna</legend>
    <label>Nombre de columna<input value={value.name} required onChange={event => onChange({ ...value, name: event.target.value })} /></label>
    <label>Tipo de columna<select value={value.dataType.kind} onChange={event => onChange({ ...value, dataType: { kind: event.target.value as VisualTypeKind }, identity: false })}>{kinds.map(kind => <option key={kind} value={kind}>{kind === 'doublePrecision' ? 'double precision' : kind}</option>)}</select></label>
    {value.dataType.kind === 'varchar' && <label>Longitud máxima<input type="number" min={1} max={10485760} value={value.dataType.length ?? ''} onChange={event => onChange({ ...value, dataType: { ...value.dataType, length: numeric(event.target.value) } })} /></label>}
    {value.dataType.kind === 'numeric' && <><label>Precisión<input type="number" min={1} max={1000} value={value.dataType.precision ?? ''} onChange={event => onChange({ ...value, dataType: { ...value.dataType, precision: numeric(event.target.value) } })} /></label><label>Escala<input type="number" min={0} max={value.dataType.precision ?? 1000} value={value.dataType.scale ?? ''} onChange={event => onChange({ ...value, dataType: { ...value.dataType, scale: numeric(event.target.value) } })} /></label></>}
    <label><span>Admite NULL</span><input type="checkbox" checked={value.nullable} disabled={value.identity || value.primaryKey} onChange={event => onChange({ ...value, nullable: event.target.checked })} /></label>
    <label><span>Clave primaria</span><input type="checkbox" checked={value.primaryKey} onChange={event => onChange({ ...value, primaryKey: event.target.checked, nullable: event.target.checked ? false : value.nullable })} /></label>
    {integer && <label><span>Autogenerar IDENTITY</span><input type="checkbox" checked={value.identity} onChange={event => onChange({ ...value, identity: event.target.checked, nullable: event.target.checked ? false : value.nullable })} /></label>}
  </fieldset>;
}

/** Mount by connection/table identity to discard stale forms and pending read results. */
export function StructureEditor(props: StructureEditorProps) {
  return <TableStructure key={JSON.stringify([props.connectionId, props.table.schema, props.table.name])} {...props} />;
}
function TableStructure({ connectionId, table, tables = [], busy = false, onDescribe, onMutate, confirm, onChanged }: StructureEditorProps) {
  const [catalog, setCatalog] = useState<StructureCatalog | null>(null);
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState('');
  const [notice, setNotice] = useState('');
  const [column, setColumn] = useState(blankColumn);
  const [rename, setRename] = useState('');
  const [editing, setEditing] = useState<ColumnInfo | null>(null);
  const [newName, setNewName] = useState('');
  const [indexName, setIndexName] = useState('');
  const [indexColumns, setIndexColumns] = useState<string[]>([]);
  const [unique, setUnique] = useState(false);
  const [constraintForm, setConstraintForm] = useState<ConstraintInfo | 'new' | null>(null);
  const [constraintRename, setConstraintRename] = useState<ConstraintInfo | null>(null);
  const [constraintName, setConstraintName] = useState('');
  const lock = useRef(false);
  const request = useRef(0);
  const schema = table.schema, name = table.name;
  const describeReference = useCallback((target: TableRef) => onDescribe(connectionId, target), [onDescribe, connectionId]);
  const load = useCallback(async () => {
    const current = ++request.current;
    setLoading(true);
    try { const result = await onDescribe(connectionId, { schema, name }); if (current === request.current) { setCatalog(result); setError(''); } }
    catch (error) { if (current === request.current) { setError(errorText(error)); setCatalog(null); } }
    finally { if (current === request.current) setLoading(false); }
  }, [connectionId, schema, name, onDescribe]);
  useEffect(() => {
    let active = true;
    const generation = request;
    void Promise.resolve().then(() => { if (active) void load(); });
    return () => { active = false; generation.current++; };
  }, [load]);
  const disabled = busy || saving || loading;
  const readonly = disabled || !catalog?.editable;
  async function mutate(action: StructureAction, required?: string, message?: string) {
    if (lock.current || readonly) return;
    lock.current = true; setSaving(true); setError(''); setNotice('');
    try {
      if (required && !await confirm(message ?? `Eliminar ${required}. Esta acción no se puede deshacer. PostgreSQL rechazará dependencias externas; no se usa CASCADE. Al eliminar una columna también se eliminan sus índices y restricciones propios.`, required)) return;
      await onMutate({ connectionId, table: { schema, name }, action, ...(required ? { confirmation: required } : {}) });
      setNotice('Cambio aplicado en PostgreSQL.');
      setColumn(blankColumn()); setConstraintForm(null); setConstraintRename(null); setEditing(null); setRename(''); setNewName(''); setIndexName(''); setIndexColumns([]);
      await load();
      await onChanged?.();
    } catch (error) { setError(errorText(error)); }
    finally { lock.current = false; setSaving(false); }
  }
  return <section className="db-operations db-structure" aria-label="Editor de estructura" aria-busy={disabled}>
    <div className="db-operation-bar"><h2>Estructura de {schema}.{name}</h2><button disabled={disabled} onClick={() => void load()}>Actualizar estructura</button></div>
    {loading && <p role="status">Cargando estructura…</p>}{error && <p role="alert" className="db-error">{error}</p>}{notice && <p role="status" className="db-notice">{notice}</p>}
    {catalog && <>
      {!catalog.editable && <p>La edición visual requiere una tabla ordinaria y permisos de propietario. Las vistas y tablas particionadas se administran desde SQL.</p>}
      <div className="db-table-scroll"><table className="db-table">
        <caption>Columnas</caption>
        <thead><tr><th>Nombre</th><th>Tipo</th><th>NULL</th><th>Valor predeterminado</th><th>Clave</th><th>Acciones</th></tr></thead>
        <tbody>{catalog.columns.map(c => {
          const identity = /^GENERATED (BY DEFAULT|ALWAYS) AS IDENTITY$/.test(c.defaultValue ?? '');
          return <tr key={c.name}>
            <td>{c.name}</td><td>{c.dataType}</td><td>{c.nullable ? 'Sí' : 'No'}</td>
            <td title={c.defaultValue ?? ''}>{c.defaultValue ?? '—'}</td><td>{c.primaryKey ? 'Primaria' : '—'}</td>
            <td>
              <Tooltip content={identity || c.generated ? 'PostgreSQL genera esta columna. Su tipo y default no se modifican desde este formulario.' : readonly ? 'Espera a que termine la operación y comprueba que puedes editar esta tabla.' : 'Cambiar el tipo o el valor predeterminado de esta columna'}><button disabled={readonly || identity || c.generated} onClick={() => { setEditing(c); setRename(''); }}>Editar tipo y default de {c.name}</button></Tooltip>
              <button disabled={readonly} onClick={() => { setRename(c.name); setNewName(c.name); }}>Renombrar {c.name}</button>
              <button disabled={readonly || c.primaryKey || identity}
                title="Cambiar si esta columna admite valores NULL."
                onClick={() => void mutate(
                  { kind: 'setNullable', name: c.name, nullable: !c.nullable },
                  `${schema}.${name}.${c.name}`,
                  `Cambiar ${schema}.${name}.${c.name} a ${c.nullable ? 'NOT NULL' : 'NULL permitido'}. ${c.nullable ? 'PostgreSQL comprobará las filas existentes y rechazará el cambio si contienen NULL. No se rellenan ni eliminan valores.' : 'Las nuevas escrituras podrán omitir un valor si las demás restricciones lo permiten.'} La operación puede bloquear la tabla y afectar tablas heredadas; se confirma aparte del editor SQL.`
                )}>{c.nullable ? 'Exigir valor en' : 'Permitir NULL en'} {c.name}</button>
              <button className="db-danger" disabled={readonly} onClick={() => void mutate({ kind: 'dropColumn', name: c.name }, `${schema}.${name}.${c.name}`)}>Eliminar columna {c.name}…</button>
            </td>
          </tr>;
        })}</tbody>
      </table></div>
      <p className="db-help">Las columnas de clave primaria e IDENTITY requieren valores no nulos. Los tipos y defaults de columnas IDENTITY o generadas se administran desde SQL. PostgreSQL comprueba los datos, permisos y restricciones antes de aplicar el cambio de NULL.</p>
      {editing && <ColumnAlterForm key={editing.name} column={editing} kinds={kinds} disabled={readonly}
        onCancel={() => setEditing(null)}
        onApply={(action, summary) => void mutate(action, `${schema}.${name}.${editing.name}`, `Cambiar ${schema}.${name}.${editing.name}: ${summary} La operación puede bloquear y reescribir la tabla, afectar tablas heredadas y se confirma aparte del editor SQL. PostgreSQL comprobará permisos, datos y dependencias; si falla se revierte este cambio.`)} />}
      {rename && <form onSubmit={event => { event.preventDefault(); if (validName(newName) && newName !== rename) void mutate({ kind: 'renameColumn', name: rename, newName }); }}><h3>Renombrar {rename}</h3><label>Nuevo nombre de columna<input required value={newName} disabled={readonly} onChange={event => setNewName(event.target.value)} /></label><button disabled={readonly || !validName(newName) || newName === rename}>Aplicar nombre</button><button type="button" disabled={disabled} onClick={() => setRename('')}>Cancelar</button></form>}
      <form onSubmit={event => { event.preventDefault(); if (validColumn(column)) void mutate({ kind: 'addColumn', column }); }}><h3>Añadir columna</h3><ColumnFields value={column} onChange={setColumn} disabled={readonly} /><p className="db-help">Los nombres admiten hasta 63 bytes UTF-8. Una columna obligatoria sin valor predeterminado fallará si ya existen filas. IDENTITY genera valores enteros. Las alteraciones pueden bloquear la tabla brevemente y afectar tablas heredadas.</p><Tooltip content={readonly ? 'Espera a que termine la operación y comprueba que puedes editar esta tabla.' : 'Introduce un nombre válido de hasta 63 bytes UTF-8 y un tipo compatible para añadir la columna.'}><button disabled={readonly || !validColumn(column)}>Añadir columna</button></Tooltip></form>
      <div><h3>Índices</h3>{catalog.indexes.length === 0 && <p>No hay índices.</p>}{catalog.indexes.map(index => <article key={index.name}><h4>{index.name}{index.primary ? ' · Primario' : index.unique ? ' · Único' : ''}{!index.valid ? ' · No válido' : ''}</h4><pre style={{ whiteSpace: 'pre-wrap', overflowWrap: 'anywhere' }}>{index.definition}</pre>{index.constraintBacked ? <p className="db-help">Respalda una restricción; se administra desde SQL.</p> : <button className="db-danger" disabled={readonly} onClick={() => void mutate({ kind: 'dropIndex', name: index.name }, `${schema}.${index.name}`)}>Eliminar índice {index.name}…</button>}</article>)}</div>
      <form onSubmit={event => { event.preventDefault(); if (validName(indexName) && indexColumns.length) void mutate({ kind: 'createIndex', name: indexName, columns: indexColumns, unique }); }}><h3>Crear índice B-tree</h3><label>Nombre del índice<input value={indexName} required disabled={readonly} onChange={event => setIndexName(event.target.value)} /></label><fieldset disabled={readonly}><legend>Columnas, en orden de selección</legend>{catalog.columns.map(c => <label key={c.name}><span>{c.name}{indexColumns.includes(c.name) ? ` (${indexColumns.indexOf(c.name) + 1})` : ''}</span><input type="checkbox" checked={indexColumns.includes(c.name)} onChange={event => setIndexColumns(previous => event.target.checked ? [...previous, c.name] : previous.filter(n => n !== c.name))} /></label>)}</fieldset><label><span>Valores únicos</span><input disabled={readonly} type="checkbox" checked={unique} onChange={event => setUnique(event.target.checked)} /></label><p className="db-help">Comprueba datos existentes. La creación bloquea escrituras durante la operación y tiene tiempo límite; para índices concurrentes o por expresión usa SQL.</p><Tooltip content={readonly ? 'Espera a que termine la operación y comprueba que puedes editar esta tabla.' : 'Introduce un nombre válido y selecciona entre una y 32 columnas para crear el índice.'}><button disabled={readonly || !validName(indexName) || indexColumns.length === 0 || indexColumns.length > 32}>Crear índice</button></Tooltip></form>
      <div><h3>Restricciones y claves foráneas</h3>
        <button disabled={readonly} onClick={() => { setConstraintForm('new'); setConstraintRename(null); }}>Nueva restricción</button>
        <p className="db-help">Las relaciones entrantes se modifican en su tabla de origen. El DDL de restricciones afecta solo a la tabla elegida; se rechaza si requiere cambios en descendientes. Eliminar una PK/UNIQUE elimina su índice; dependencias externas se protegen con RESTRICT.</p>
        {catalog.constraints.length === 0 && <p>No hay restricciones.</p>}
        {catalog.constraints.map(c => <article key={`${c.schema}.${c.table}.${c.name}`}>
          <h4>{c.schema}.{c.table} · {c.name}{!c.validated ? ' · Sin validar' : ''}</h4>
          <pre style={{ whiteSpace: 'pre-wrap', overflowWrap: 'anywhere' }}>{c.definition}</pre>
          {c.referencedTable && <p>Referencia: {c.referencedSchema}.{c.referencedTable}</p>}
          {c.schema === schema && c.table === name ? <>
            <button disabled={readonly} onClick={() => { setConstraintForm(c); setConstraintRename(null); }}>Editar restricción {c.name}</button>
            <button disabled={readonly} onClick={() => { setConstraintRename(c); setConstraintName(c.name); setConstraintForm(null); }}>Renombrar restricción {c.name}</button>
            {!c.validated && <button disabled={readonly} onClick={() => void mutate({ kind: 'validateConstraint', name: c.name }, constraintTarget(table, c.name), `Validar ${constraintTarget(table, c.name)}. PostgreSQL comprobará las filas existentes. Puede bloquear tablas; no cambia los datos.`)}>Validar restricción {c.name}</button>}
            <button className="db-danger" disabled={readonly} onClick={() => void mutate({ kind: 'dropConstraint', name: c.name }, constraintTarget(table, c.name), `Eliminar ${constraintTarget(table, c.name)}. Se dejarán de comprobar sus reglas y se eliminará su índice si lo respalda. Las dependencias externas se protegen con RESTRICT. No se puede deshacer después de confirmar.`)}>Eliminar restricción {c.name}…</button>
          </> : <p>Relación entrante; administra esta restricción desde {c.schema}.{c.table}.</p>}
        </article>)}
      </div>
      {constraintRename && <form onSubmit={event => { event.preventDefault(); if (validName(constraintName) && constraintName !== constraintRename.name) void mutate({ kind: 'renameConstraint', name: constraintRename.name, newName: constraintName }, constraintTarget(table, constraintRename.name), `Renombrar ${constraintTarget(table, constraintRename.name)} a ${constraintName}. No cambia las reglas ni los datos.`); }}>
        <label>Nuevo nombre de restricción<input disabled={readonly} value={constraintName} onChange={event => setConstraintName(event.target.value)} /></label>
        <button disabled={readonly || !validName(constraintName) || constraintName === constraintRename.name}>Aplicar nombre de restricción</button>
        <button type="button" disabled={disabled} onClick={() => setConstraintRename(null)}>Cancelar nombre</button>
      </form>}
      {constraintForm && <ConstraintEditor key={JSON.stringify(constraintForm === 'new' ? ['create'] : ['replace', constraintForm.name])}
        table={table} tables={tables.length ? tables : [{ ...table, kind: 'r' }]} columns={catalog.columns} disabled={readonly}
        replacing={constraintForm === 'new' ? null : constraintForm} onCancel={() => setConstraintForm(null)}
        onDescribe={describeReference}
        onApply={(action, target, message) => void mutate(action, target, message)} />}

    </>}
  </section>;
}

export interface StructureCreatorProps {
  connectionId: string;
  schema: string;
  busy?: boolean;
  onMutate(input: StructureInput): Promise<void>;
  onChanged?(): void | Promise<void>;
}
/** May be mounted in the database overview, including when no table exists. */
export function StructureCreator(props: StructureCreatorProps) {
  return <Creator key={JSON.stringify([props.connectionId, props.schema])} {...props} />;
}
function Creator({ connectionId, schema, busy = false, onMutate, onChanged }: StructureCreatorProps) {
  const [schemaName, setSchemaName] = useState('');
  const [tableName, setTableName] = useState('');
  const [columns, setColumns] = useState<ColumnDefinition[]>([blankColumn()]);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState('');
  const [notice, setNotice] = useState('');
  const lock = useRef(false);
  const disabled = busy || saving;
  const tableValid = validName(schema) && validName(tableName) && columns.every(validColumn) && new Set(columns.map(c => c.name)).size === columns.length && columns.filter(c => c.primaryKey).length <= 1;
  async function create(table: TableRef, action: StructureAction) {
    if (disabled || lock.current) return;
    lock.current = true; setSaving(true); setError(''); setNotice('');
    try {
      await onMutate({ connectionId, table, action });
      setNotice(action.kind === 'createSchema' ? 'Esquema creado en PostgreSQL.' : 'Tabla creada en PostgreSQL.');
      if (action.kind === 'createSchema') setSchemaName(''); else { setTableName(''); setColumns([blankColumn()]); }
      await onChanged?.();
    } catch (error) { setError(errorText(error)); }
    finally { lock.current = false; setSaving(false); }
  }
  return <section className="db-operations db-structure" aria-label="Crear estructura" aria-busy={disabled}>
    {error && <p className="db-error" role="alert">{error}</p>}{notice && <p className="db-notice" role="status">{notice}</p>}
    <form onSubmit={event => { event.preventDefault(); if (validName(schemaName)) void create({ schema: schemaName, name: '' }, { kind: 'createSchema' }); }}><h3>Crear esquema</h3><label>Nombre del esquema<input value={schemaName} required disabled={disabled} onChange={event => setSchemaName(event.target.value)} /></label><button disabled={disabled || !validName(schemaName) || schemaName.startsWith('pg_') || schemaName === 'information_schema'}>Crear esquema</button></form>
    <form onSubmit={event => { event.preventDefault(); if (tableValid) void create({ schema, name: tableName }, { kind: 'createTable', columns }); }}><h3>Crear tabla en {schema || 'un esquema'}</h3><label>Nombre de tabla<input value={tableName} required disabled={disabled || !schema} onChange={event => setTableName(event.target.value)} /></label>{columns.map((column, index) => <div key={index}><h4>Columna {index + 1}</h4><ColumnFields value={column} disabled={disabled} onChange={value => setColumns(previous => previous.map((c, i) => i === index ? value : c))} />{columns.length > 1 && <button type="button" disabled={disabled} onClick={() => setColumns(previous => previous.filter((_, i) => i !== index))}>Quitar columna {index + 1}</button>}</div>)}<button type="button" disabled={disabled || columns.length >= 128} onClick={() => setColumns(previous => [...previous, blankColumn()])}>Otra columna</button><p className="db-help">Usa nombres únicos de hasta 63 bytes UTF-8 y selecciona hasta una clave primaria. No se crean valores predeterminados ni relaciones automáticamente; usa SQL para definiciones avanzadas.</p><button disabled={disabled || !tableValid}>Crear tabla</button></form>
  </section>;
}
