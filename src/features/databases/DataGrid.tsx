import { KeyRound, Pencil, MoreHorizontal } from 'lucide-react';
import type { DataPage, DataRow } from './types';
import { Action } from './Controls';
import { useContextMenu } from './ContextMenu';
export const rowKey = (row: DataRow) => row.identity ? JSON.stringify(row.identity) : JSON.stringify(row.cells);
export function DataGrid({ page, busy, selected, canInsert, onSelect, onEdit, onDelete, onDuplicate, onSort }: {
  page: DataPage; busy: boolean; selected: DataRow | null; canInsert: boolean;
  onSelect(row: DataRow): void; onEdit(row: DataRow): void; onDelete(row: DataRow): void; onDuplicate(row: DataRow): void; onSort(column: string): void;
}) {
  const menu = useContextMenu();
  const complete = (row: DataRow) => !row.cells.some(cell => cell.truncated);
  const items = (row: DataRow) => [
    { label: 'Editar registro', action: () => onEdit(row), disabled: busy || !page.editable || !complete(row) },
    { label: 'Duplicar registro', action: () => onDuplicate(row), disabled: busy || !canInsert || !complete(row) },
    { label: 'Eliminar registro', action: () => onDelete(row), disabled: busy || !page.editable, danger: true },
  ];
  return <><div className="db-table-scroll" tabIndex={0} aria-label="Datos de la tabla"><table className="db-table"><thead><tr><th scope="col">Seleccionar</th><th scope="col">#</th>{page.columns.map(column => <th key={column.name} scope="col"><Action tip={`Ordenar por ${column.name}`} disabled={busy} onClick={() => onSort(column.name)}>{column.primaryKey && <KeyRound size={12} aria-label="Clave primaria" />}{column.name}</Action><small>{column.dataType}</small></th>)}<th scope="col">Acciones</th></tr></thead>
    <tbody>{page.rows.map((row, index) => <tr key={row.identity ? rowKey(row) : index} aria-selected={selected === row} tabIndex={0} onClick={() => { if (!busy) onSelect(row); }} onDoubleClick={() => { if (!busy && page.editable && complete(row)) onEdit(row); }} onContextMenu={event => menu.open(event, `Acciones del registro ${page.offset + index + 1}`, items(row), true)} onKeyDown={event => {
      if (event.target !== event.currentTarget) return;
      if (event.key === 'Enter' && !busy && page.editable && complete(row)) { event.preventDefault(); onEdit(row); }
      if (event.key === ' ' && !busy) { event.preventDefault(); onSelect(row); }
    }}><td><input type="radio" name="db-selected-row" aria-label={`Seleccionar registro ${page.offset + index + 1}`} checked={selected === row} disabled={busy} onClick={event => event.stopPropagation()} onChange={() => onSelect(row)} /></td><td>{page.offset + index + 1}</td>{row.cells.map((cell, c) => <td key={page.columns[c].name} className={cell.value === null ? 'db-null' : ''} title={cell.value === null ? 'NULL' : cell.truncated ? 'Valor truncado; consulta la columna completa desde SQL.' : cell.value}>{cell.value === null ? 'NULL' : cell.value === '' ? <span className="db-null">Texto vacío</span> : cell.value}{cell.truncated && <span className="db-truncated">… truncado</span>}</td>)}<td onClick={event => event.stopPropagation()} onDoubleClick={event => event.stopPropagation()}><div className="db-row-actions"><Action aria-label={`Editar registro ${page.offset + index + 1}`} tip={page.editable ? 'Editar este registro' : 'La edición visual requiere una tabla con clave primaria'} disabled={busy || !page.editable || !complete(row)} onClick={() => onEdit(row)}><Pencil size={13} />Editar</Action><Action aria-label={`Acciones del registro ${page.offset + index + 1}`} tip="Editar, duplicar o eliminar este registro" aria-haspopup="menu" disabled={busy} onClick={event => menu.open(event, `Acciones del registro ${page.offset + index + 1}`, items(row))}><MoreHorizontal size={15} /></Action></div></td></tr>)}</tbody></table>
    {!page.rows.length && <p className="db-empty">No hay registros que coincidan con el filtro.</p>}</div>{menu.popup}</>;
}
