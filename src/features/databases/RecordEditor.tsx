import { useId, useState } from 'react';
import type { ColumnInfo, DataRow } from './types';
import { Action } from './Controls';
type ValueMode = 'value' | 'null' | 'default';
export function RecordEditor({ columns, row, mode, busy, onSave, onClose }: {columns: ColumnInfo[];row: DataRow|null;mode:'insert'|'update'|'duplicate';busy:boolean;onSave(values:Record<string,string|null>):Promise<void>;onClose():void}) {
 const guideId=useId();
 const initial=Object.fromEntries(columns.map((c,i)=>[c.name,row?row.cells[i].value:null]));
 const [values,setValues]=useState<Record<string,string>>(()=>Object.fromEntries(columns.map(c=>[c.name,initial[c.name]??''])));
 const [modes,setModes]=useState<Record<string,ValueMode>>(()=>Object.fromEntries(columns.map(c=>[c.name,c.generated||((mode==='insert'&&c.defaultValue)||(mode==='duplicate'&&c.primaryKey))?'default':row?initial[c.name]===null?'null':'value':c.nullable?'null':'value'])));
 const changed=Object.fromEntries(columns.filter(c=>!c.generated&&modes[c.name]!=='default'&&(mode!=='update'||(modes[c.name]==='null'?null:values[c.name])!==initial[c.name])).map(c=>[c.name,modes[c.name]==='null'?null:values[c.name]]));
 return <aside className="db-record" aria-label="Editor de registro"><div className="db-pane-heading"><h2>{mode==='update'?'Editar registro':mode==='duplicate'?'Duplicar registro':'Nuevo registro'}</h2><Action tip="Descartar edición" aria-label="Cerrar editor" disabled={busy} onClick={onClose}>×</Action></div>
 <form onSubmit={event=>{event.preventDefault();void onSave(changed);}}>
 <p id={guideId} className="db-help db-record-guide">Introduce el valor de cada campo. NULL significa sin valor; Predeterminado deja que PostgreSQL lo genere. Un texto vacío se guarda como texto vacío. Las columnas generadas se completan en PostgreSQL y no se editan aquí.</p>
 {columns.map(column=><div className="db-record-field" key={column.name}>
  <label>{column.name}<small>{column.dataType}{column.primaryKey?' · clave primaria':''}</small><textarea aria-describedby={guideId} title={busy?'Espera a que termine la operación actual.':column.generated?'PostgreSQL genera el valor de esta columna.':modes[column.name]!=='value'?'Selecciona Valor para escribir en este campo.':undefined} aria-label={column.name} rows={2} disabled={busy||column.generated||modes[column.name]!=='value'} placeholder={modes[column.name]==='default'?'Predeterminado':modes[column.name]==='null'?'NULL':undefined} value={modes[column.name]==='value'?values[column.name]:''} onChange={event=>{setValues({...values,[column.name]:event.target.value});setModes({...modes,[column.name]:'value'});}}/></label>
  <select aria-describedby={guideId} title={busy?'Espera a que termine la operación actual.':column.generated?'PostgreSQL genera el valor de esta columna.':undefined} aria-label={`Modo de ${column.name}`} disabled={busy||column.generated} value={modes[column.name]} onChange={event=>setModes({...modes,[column.name]:event.target.value as ValueMode})}>
   <option value="value">Valor</option>{column.nullable&&<option value="null">NULL · sin valor</option>}{(mode!=='update'||column.generated)&&<option value="default">{column.generated?'Generado por PostgreSQL':'Predeterminado'}</option>}
  </select>
  {modes[column.name]==='default'&&<small className="db-help">{column.defaultValue??'Se aplicarán las reglas de la columna'}</small>}
 </div>)}
 <div className="db-form-actions"><button type="button" disabled={busy} onClick={onClose}>Descartar</button><button className="db-primary" disabled={busy||(mode==='update'&&!Object.keys(changed).length)}>Guardar cambios</button></div>
 </form></aside>;
}
