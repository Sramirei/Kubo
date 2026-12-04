import { useState } from 'react';
import type { ColumnInfo } from './types';
import type { ColumnDefault, StructureAction, VisualType, VisualTypeKind } from './StructureEditor';

interface Props {
  column: ColumnInfo;
  kinds: VisualTypeKind[];
  disabled: boolean;
  onApply(action: StructureAction, summary: string): void;
  onCancel(): void;
}
type DefaultMode = '' | 'literal' | 'null' | 'currentDate' | 'currentTimestamp' | 'remove';
export function ColumnAlterForm({ column, kinds, disabled, onApply, onCancel }: Props) {
  const [type, setType] = useState<VisualType | null>(null);
  const [mode, setMode] = useState<DefaultMode>('');
  const [literal, setLiteral] = useState('');
  const numeric = (value: string) => value === '' ? null : Number(value);
  const validType = type != null
    && (type.length == null || (Number.isInteger(type.length) && type.length >= 1 && type.length <= 10485760))
    && (type.precision == null || (Number.isInteger(type.precision) && type.precision >= 1 && type.precision <= 1000))
    && (type.scale == null || (Number.isInteger(type.scale) && type.scale >= 0 && type.precision != null && type.scale <= type.precision));
  const validDefault = mode !== '' && (mode !== 'literal' || (!literal.includes('\0') && new TextEncoder().encode(literal).length <= 8192));
  return <section aria-label={`Editar columna ${column.name}`}>
    <h3>Tipo y predeterminado de {column.name}</h3>
    <p>Tipo actual: {column.dataType}</p><p>Predeterminado actual: <code>{column.defaultValue ?? 'Sin predeterminado'}</code></p>
    <form onSubmit={event => {
      event.preventDefault();
      if (!disabled && validType && type) onApply({ kind: 'setColumnType', name: column.name, dataType: type },
        `Tipo nuevo: ${type.kind}${type.length != null ? `(${type.length})` : type.precision != null ? `(${type.precision},${type.scale ?? 0})` : ''}. Las conversiones del motor pueden redondear valores o perder precisión. No se fuerza una conversión con USING ni se quitan defaults o restricciones automáticamente.`);
    }}>
      <fieldset disabled={disabled} className="db-form-grid"><legend>Cambiar tipo</legend>
        <label>Nuevo tipo<select value={type?.kind ?? ''} onChange={event => setType(event.target.value ? { kind: event.target.value as VisualTypeKind } : null)}>
          <option value="">Selecciona un tipo</option>{kinds.map(kind => <option key={kind} value={kind}>{kind === 'doublePrecision' ? 'double precision' : kind}</option>)}
        </select></label>
        {type?.kind === 'varchar' && <label>Nueva longitud máxima<input type="number" min={1} max={10485760} value={type.length ?? ''} onChange={event => setType({ ...type, length: numeric(event.target.value) })} /></label>}
        {type?.kind === 'numeric' && <>
          <label>Nueva precisión<input type="number" min={1} max={1000} value={type.precision ?? ''} onChange={event => setType({ ...type, precision: numeric(event.target.value) })} /></label>
          <label>Nueva escala<input type="number" min={0} max={type.precision ?? 1000} value={type.scale ?? ''} onChange={event => setType({ ...type, scale: numeric(event.target.value) })} /></label>
        </>}
      </fieldset>
      <p className="db-help">Puede reescribir la tabla, bloquear otras operaciones y redondear valores al reducir precisión. Las conversiones que requieren una expresión se realizan desde SQL.</p>
      <button disabled={disabled || !validType}>Aplicar tipo</button>
    </form>
    <form onSubmit={event => {
      event.preventDefault();
      if (disabled || !validDefault) return;
      if (mode === 'remove') onApply({ kind: 'dropColumnDefault', name: column.name }, 'Quitar el predeterminado. No modifica filas existentes.');
      else {
        const value: ColumnDefault = mode === 'literal' ? { kind: 'literal', value: literal } : { kind: mode as 'null' | 'currentDate' | 'currentTimestamp' };
        const description = mode === 'literal' ? `Literal ${JSON.stringify(literal)}` : mode === 'null' ? 'NULL' : mode === 'currentDate' ? 'CURRENT_DATE' : 'CURRENT_TIMESTAMP';
        onApply({ kind: 'setColumnDefault', name: column.name, value }, `Nuevo predeterminado: ${description}. Solo afecta a escrituras futuras que usen el predeterminado; no modifica filas existentes.`);
      }
    }}>
      <label>Nuevo predeterminado<select disabled={disabled} value={mode} onChange={event => setMode(event.target.value as DefaultMode)}>
        <option value="">Selecciona una acción</option><option value="literal">Valor literal</option><option value="null">NULL</option>
        <option value="currentDate">Fecha actual · CURRENT_DATE</option><option value="currentTimestamp">Fecha y hora actual · CURRENT_TIMESTAMP</option><option value="remove">Quitar predeterminado</option>
      </select></label>
      {mode === 'literal' && <label>Valor literal<textarea disabled={disabled} value={literal} onChange={event => setLiteral(event.target.value)} /></label>}
      <p className="db-help">Un literal es un valor, sin comillas SQL; puede estar vacío. Máximo 8192 bytes UTF-8, sin NUL. NULL es distinto del texto NULL. PostgreSQL valida el tipo. Un default NULL no elimina NOT NULL y puede impedir nuevas inserciones. Las expresiones avanzadas se definen desde SQL.</p>
      <button disabled={disabled || !validDefault}>Aplicar predeterminado</button>
    </form>
    <button type="button" disabled={disabled} onClick={onCancel}>Cerrar edición de columna</button>
  </section>;
}
