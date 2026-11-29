import { useState } from 'react';
import type { ColumnInfo, DataRow } from './types';
import { Action } from './Controls';
export function RecordEditor({ columns, row, mode, busy, onSave, onClose }: {columns: ColumnInfo[];row: DataRow|null;mode:'insert'|'update'|'duplicate';busy:boolean;onSave(values:Record<string,string|null>):Promise<void>;onClose():void}) {
 const initial=Object.fromEntries(columns.map((c,i)=>[c.name,row?row.cells[i].value:(!c.nullable&&!c.defaultValue?'':null)]));
 const [values,setValues]=useState<Record<string,string|null>>(initial);
 const [included,setIncluded]=useState<Set<string>>(()=>new Set(mode==='duplicate'?columns.filter(c=>!c.primaryKey&&!c.generated).map(c=>c.name):mode==='insert'?columns.filter(c=>!c.generated&&!c.nullable&&!c.defaultValue).map(c=>c.name):[]));
 const changed=mode==='update'?Object.fromEntries(Object.entries(values).filter(([name,value])=>value!==initial[name])):Object.fromEntries(Object.entries(values).filter(([name])=>included.has(name)));
 const dirty=Object.keys(changed).length>0;
 return <aside className="db-record" aria-label="Editor de registro"><div className="db-pane-heading"><h2>{mode==='update'?'Editar registro':mode==='duplicate'?'Duplicar registro':'Nuevo registro'}</h2><Action tip="Descartar edición" aria-label="Cerrar editor" disabled={busy} onClick={()=>{onClose();}}>×</Action></div>
 <form onSubmit={event=>{event.preventDefault();void onSave(changed);}}>
 {columns.map(column=><div className="db-record-field" key={column.name}>
  <label>{column.name}<small>{column.dataType}{column.primaryKey?' · clave primaria':''}</small><textarea aria-label={column.name} rows={2} disabled={busy||column.generated||(mode!=='update'&&!included.has(column.name))} value={values[column.name]??''} onChange={event=>setValues({...values,[column.name]:event.target.value})}/></label>
  {!column.generated&&<div className="db-field-options"><label><input type="checkbox" checked={values[column.name]===null} disabled={busy||(mode!=='update'&&!included.has(column.name))} onChange={event=>setValues({...values,[column.name]:event.target.checked?null:''})}/>NULL</label>{mode!=='update'&&<label><input type="checkbox" checked={included.has(column.name)} disabled={busy} onChange={event=>setIncluded(previous=>{const next=new Set(previous);if(event.target.checked)next.add(column.name);else next.delete(column.name);return next;})}/>Enviar valor</label>}</div>}
  {mode!=='update'&&!included.has(column.name)&&<small className="db-help">{column.generated?'Generado por PostgreSQL':column.defaultValue?'Usará su valor predeterminado':'Columna omitida: PostgreSQL aplicará sus reglas'}</small>}
 </div>)}
 <div className="db-form-actions"><button type="button" disabled={busy} onClick={()=>{onClose();}}>Descartar</button><button className="db-primary" disabled={busy||(mode==='update'&&!dirty)}>Guardar cambios</button></div>
 </form></aside>;
}
