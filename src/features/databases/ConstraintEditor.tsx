import { useEffect, useState } from 'react';
import type { ColumnInfo, TableInfo, TableRef } from './types';
import type { ConstraintInfo, StructureAction, StructureCatalog } from './StructureEditor';

export type ReferentialAction = 'noAction' | 'restrict' | 'cascade' | 'setNull' | 'setDefault';
export type CheckOperator = 'equal' | 'notEqual' | 'greater' | 'greaterOrEqual' | 'less' | 'lessOrEqual' | 'isNull' | 'isNotNull';
export type ConstraintDefinition =
  | { kind: 'primaryKey' | 'unique'; name: string; columns: string[] }
  | { kind: 'check'; name: string; column: string; operator: CheckOperator; value: string | null }
  | { kind: 'foreignKey'; name: string; columns: string[]; referencedTable: TableRef; referencedColumns: string[]; onDelete: ReferentialAction; onUpdate: ReferentialAction };
interface Props {
  columns: ColumnInfo[]; table: TableRef; tables: TableInfo[]; disabled: boolean;
  replacing: ConstraintInfo | null; onCancel(): void;
  onDescribe(table: TableRef): Promise<StructureCatalog>;
  onApply(action: StructureAction, target: string, message: string): void;
}
export function constraintTarget(table: TableRef, name: string): string {
  return [table.schema, table.name, name].map(value => /^[A-Za-z_][A-Za-z0-9_]*$/.test(value) ? value : `"${value.replaceAll('"', '""')}"`).join('.');
}
const nameValid = (name: string) => !!name.trim() && !name.includes('\0') && new TextEncoder().encode(name).length <= 63;
const refActions: [ReferentialAction, string][] = [['noAction', 'NO ACTION'], ['restrict', 'RESTRICT'], ['cascade', 'CASCADE'], ['setNull', 'SET NULL'], ['setDefault', 'SET DEFAULT']];
const checkOperators: [CheckOperator, string][] = [['equal', '='], ['notEqual', '≠'], ['greater', '>'], ['greaterOrEqual', '≥'], ['less', '<'], ['lessOrEqual', '≤'], ['isNull', 'IS NULL'], ['isNotNull', 'IS NOT NULL']];
export function ConstraintEditor({ columns, table, tables, disabled, replacing, onCancel, onApply, onDescribe }: Props) {
  const [kind, setKind] = useState<ConstraintDefinition['kind']>('unique');
  const [name, setName] = useState(replacing?.name ?? '');
  const [selected, setSelected] = useState<string[]>([]);
  const [targetKey, setTargetKey] = useState('');
  const [referenceColumns, setReferenceColumns] = useState<ColumnInfo[]>([]);
  const [referenceSelected, setReferenceSelected] = useState<string[]>([]);
  const [onDelete, setOnDelete] = useState<ReferentialAction>('noAction');
  const [onUpdate, setOnUpdate] = useState<ReferentialAction>('noAction');
  const [checkColumn, setCheckColumn] = useState('');
  const [operator, setOperator] = useState<CheckOperator>('equal');
  const [value, setValue] = useState('');
  const [referenceState, setReferenceState] = useState('');
  const nullCheck = operator === 'isNull' || operator === 'isNotNull';
  const candidates = tables.filter(t => t.kind === 'r' || t.kind === 'p');
  const target = candidates.find(t => JSON.stringify([t.schema, t.name]) === targetKey);
  const refSchema = target?.schema, refName = target?.name;
  useEffect(() => {
    let active = true;
    if (kind !== 'foreignKey' || !refSchema || !refName) return;
    void onDescribe({ schema: refSchema, name: refName }).then(catalog => {
      if (active) { setReferenceColumns(catalog.columns); setReferenceState(''); }
    }).catch(() => { if (active) { setReferenceColumns([]); setReferenceState('No se pudieron leer las columnas de destino. Selecciona la tabla de nuevo para reintentar.'); } });
    return () => { active = false; };
  }, [kind, refSchema, refName, onDescribe]);
  const valid = nameValid(name) && (kind === 'check'
    ? columns.some(c => c.name === checkColumn) && (nullCheck || (!value.includes('\0') && new TextEncoder().encode(value).length <= 8192))
    : selected.length > 0 && selected.length <= 32 && selected.every(name => columns.some(c => c.name === name)) && (kind !== 'foreignKey' || (!!target && referenceState === '' && referenceSelected.length === selected.length && referenceSelected.every(name => referenceColumns.some(c => c.name === name)))));
  function submit() {
    if (!valid || disabled) return;
    let constraint: ConstraintDefinition;
    if (kind === 'check') constraint = { kind, name, column: checkColumn, operator, value: nullCheck ? null : value };
    else if (kind === 'foreignKey' && target) constraint = { kind, name, columns: selected, referencedTable: { schema: target.schema, name: target.name }, referencedColumns: referenceSelected, onDelete, onUpdate };
    else constraint = { kind: kind as 'primaryKey' | 'unique', name, columns: selected };
    const targetName = constraintTarget(table, replacing?.name ?? name);
    const summary = kind === 'foreignKey'
      ? `FOREIGN KEY (${selected.join(', ')}) → ${target?.schema}.${target?.name} (${referenceSelected.join(', ')}), ON DELETE ${onDelete}, ON UPDATE ${onUpdate}. CASCADE puede modificar o eliminar filas relacionadas; SET NULL/DEFAULT cambia sus valores.`
      : kind === 'check' ? `CHECK ${checkColumn} ${operator} ${nullCheck ? '' : JSON.stringify(value)}. Los NULL cumplen CHECK salvo que se exija IS NOT NULL.` : `${kind === 'primaryKey' ? 'PRIMARY KEY' : 'UNIQUE'} (${selected.join(', ')}).`;
    onApply(replacing ? { kind: 'replaceConstraint', name: replacing.name, constraint } : { kind: 'addConstraint', constraint }, targetName,
      `${replacing ? 'Reemplazar' : 'Crear'} ${targetName}: ${summary} Se validan las filas existentes; puede bloquear tablas. El cambio se limita a la tabla elegida con ONLY; se rechaza si PostgreSQL exige modificar descendientes. ${replacing ? 'La definición anterior se elimina con RESTRICT y se reemplaza en una única transacción; si falla se conserva.' : ''} Se confirma aparte del editor SQL.`);
  }
  return <section aria-label="Definir restricción"><h3>{replacing ? `Reemplazar ${replacing.name}` : 'Crear restricción'}</h3>
    {replacing && <pre style={{ whiteSpace: 'pre-wrap' }}>{replacing.definition}</pre>}
    <form onSubmit={event => { event.preventDefault(); submit(); }}><fieldset disabled={disabled} className="db-form-grid"><legend>Definición</legend>
      <label>Nombre de restricción<input required value={name} onChange={event => setName(event.target.value)} /></label>
      <label>Tipo de restricción<select aria-label="Tipo de restricción" value={kind} onChange={event => setKind(event.target.value as ConstraintDefinition['kind'])}><option value="unique">UNIQUE</option><option value="primaryKey">PRIMARY KEY</option><option value="check">CHECK</option><option value="foreignKey">FOREIGN KEY</option></select></label>
      {kind === 'check' ? <>
        <label>Columna CHECK<select aria-label="Columna CHECK" value={checkColumn} onChange={event => setCheckColumn(event.target.value)}><option value="">Selecciona una columna</option>{columns.map(c => <option key={c.name} value={c.name}>{c.name}</option>)}</select></label>
        <label>Comparación CHECK<select aria-label="Comparación CHECK" value={operator} onChange={event => setOperator(event.target.value as CheckOperator)}>{checkOperators.map(([op,label]) => <option value={op} key={op}>{label}</option>)}</select></label>
        {!nullCheck && <label>Literal CHECK<input value={value} onChange={event => setValue(event.target.value)} /></label>}
      </> : <fieldset><legend>Columnas de origen en orden</legend>{columns.map(c => <label key={c.name}><span>{c.name}{selected.includes(c.name) ? ` (${selected.indexOf(c.name) + 1})` : ''}</span><input type="checkbox" checked={selected.includes(c.name)} onChange={event => setSelected(old => event.target.checked ? [...old,c.name] : old.filter(n => n !== c.name))} /></label>)}</fieldset>}
      {kind === 'foreignKey' && <>
        <label>Tabla referenciada<select aria-label="Tabla referenciada" value={targetKey} onChange={event => { setTargetKey(event.target.value); setReferenceColumns([]); setReferenceSelected([]); setReferenceState('Cargando columnas de destino…'); }}><option value="">Selecciona una tabla</option>{candidates.map(t => <option key={JSON.stringify([t.schema,t.name])} value={JSON.stringify([t.schema,t.name])}>{t.schema}.{t.name}</option>)}</select></label>
        {referenceState && <p role="status">{referenceState}</p>}
        <fieldset><legend>Columnas de destino en orden</legend>{referenceColumns.map(c => <label key={c.name}><span>{c.name}{referenceSelected.includes(c.name) ? ` (${referenceSelected.indexOf(c.name) + 1})` : ''}</span><input type="checkbox" checked={referenceSelected.includes(c.name)} onChange={event => setReferenceSelected(old => event.target.checked ? [...old,c.name] : old.filter(n => n !== c.name))} /></label>)}</fieldset>
        <label>Al eliminar referencia<select aria-label="Al eliminar referencia" value={onDelete} onChange={event => setOnDelete(event.target.value as ReferentialAction)}>{refActions.map(([action,label]) => <option key={action} value={action}>{label}</option>)}</select></label>
        <label>Al actualizar referencia<select aria-label="Al actualizar referencia" value={onUpdate} onChange={event => setOnUpdate(event.target.value as ReferentialAction)}>{refActions.map(([action,label]) => <option key={action} value={action}>{label}</option>)}</select></label>
      </>}
    </fieldset><p className="db-help">Los nombres y columnas se validan; PostgreSQL decide compatibilidad, permisos y dependencias. Claves compuestas requieren el mismo orden y cantidad de columnas. Para CHECK con expresiones avanzadas usa SQL.</p>
      <button disabled={disabled || !valid}>{replacing ? 'Reemplazar restricción' : 'Crear restricción'}</button><button type="button" disabled={disabled} onClick={onCancel}>Cerrar definición</button>
    </form>
  </section>;
}
