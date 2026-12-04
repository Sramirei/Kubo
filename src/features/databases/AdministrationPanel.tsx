import { Tooltip } from '../../Tooltip';
import { useCallback, useEffect, useRef, useState } from 'react';
import type { TableInfo, TableRef } from './types';
import { errorMessage, qualifiedName } from './client';
export interface RoleInfo { name:string;login:boolean;superuser:boolean;inherit:boolean;createDb:boolean;createRole:boolean;memberships:string[] }
export interface ProgrammableObject {kind:string;schema:string;name:string;identity:string;definition:string}
export interface RelationEdge {schema:string;table:string;name:string;targetSchema:string;targetTable:string;definition:string}
export type AdminAction = {kind:'createRole'|'dropRole';name:string}|{kind:'renameRole';name:string;newName:string}|{kind:'setRoleLogin';name:string;login:boolean}|{kind:'grantMembership'|'revokeMembership';name:string;member:string}|{kind:'grantTable'|'revokeTable';name:string;table:TableRef;privilege:string};
export interface AdminClient {roles(id:string):Promise<RoleInfo[]>;objects(id:string):Promise<ProgrammableObject[]>;relations(id:string):Promise<RelationEdge[]>;operation(id:string,action:AdminAction,confirmation:string):Promise<void>}
interface Props {id:string;client:AdminClient;tables:TableInfo[];query:string;busy:boolean;onBusy(value:boolean):void;confirm(message:string,required:string):Promise<boolean>;onSql(sql:string):void;onTable(table:TableRef):void}
const validName=(value:string)=>!!value.trim()&&!value.includes('\0')&&new TextEncoder().encode(value).length<=63;
export function AdministrationPanel(props:Props) {return <AdminContents key={props.id} {...props}/>;}
function AdminContents({id,client,tables,query,busy,onBusy,confirm,onSql,onTable}:Props) {
  const [roles,setRoles]=useState<RoleInfo[]>([]),[objects,setObjects]=useState<ProgrammableObject[]>([]),[relations,setRelations]=useState<RelationEdge[]>([]);
  const [error,setError]=useState(''),[notice,setNotice]=useState(''),[loading,setLoading]=useState(true);
  const [newRole,setNewRole]=useState(''),[role,setRole]=useState(''),[newName,setNewName]=useState(''),[member,setMember]=useState(''),[tableKey,setTableKey]=useState(''),[privilege,setPrivilege]=useState('select');
  const [graph,setGraph]=useState(''); const active=useRef(true), lock=useRef(false);
  const load=useCallback(async()=>{setLoading(true);setError('');try {const values=await Promise.all([client.roles(id),client.objects(id),client.relations(id)]);if(active.current){setRoles(values[0]);setObjects(values[1]);setRelations(values[2]);}}catch(error){if(active.current)setError(errorMessage(error));}finally{if(active.current)setLoading(false);}},[id,client]);
  useEffect(()=>{active.current=true;void Promise.resolve().then(()=>{if(active.current)void load();});return()=>{active.current=false;};},[load]);
  const disabled=busy||loading;
  async function perform(action:AdminAction,message:string) {
    if(lock.current||disabled)return;lock.current=true;onBusy(true);setError('');setNotice('');
    try {if(!await confirm(`${message} Destino: ${JSON.stringify(action.name)}. PostgreSQL aplica los permisos reales de esta sesión.`,action.name))return;await client.operation(id,action,action.name);if(!active.current)return;setNotice('Cambio de administración aplicado.');setNewRole('');setNewName('');await load();}catch(error){if(active.current)setError(errorMessage(error));}finally{lock.current=false;onBusy(false);}
  }
  const selectedRole=roles.find(r=>r.name===role);
  const selectedTable=tables.find(t=>JSON.stringify([t.schema,t.name])===tableKey);
  const search=query.trim().toLocaleLowerCase();
  const graphTables=Array.from(new Set(relations.flatMap(r=>[JSON.stringify([r.schema,r.table]),JSON.stringify([r.targetSchema,r.targetTable])])));
  const edges=relations.filter(r=>!graph||JSON.stringify([r.schema,r.table])===graph||JSON.stringify([r.targetSchema,r.targetTable])===graph);
  return <section className="db-operations" aria-label="Administración PostgreSQL" aria-busy={disabled}>
    <div className="db-operation-bar"><h2>Administración</h2><button disabled={disabled} onClick={()=>void load()}>Actualizar administración</button></div>
    {error&&<p role="alert" className="db-error">{error}</p>}{notice&&<p role="status">{notice}</p>}{loading&&<p role="status">Cargando administración…</p>}
    <section><h3>Roles y permisos</h3><p className="db-help">Los roles son globales al servidor. Crear añade un rol sin login ni privilegios elevados; gestionar contraseñas y atributos avanzados se hace desde SQL.</p>
      <form onSubmit={event=>{event.preventDefault();if(validName(newRole))void perform({kind:'createRole',name:newRole},'Crear un rol NOLOGIN, sin SUPERUSER, CREATEDB, CREATEROLE, REPLICATION ni BYPASSRLS.');}}><label>Nuevo rol<input disabled={disabled} value={newRole} onChange={event=>setNewRole(event.target.value)}/></label><Tooltip content={disabled ? 'Espera a que termine la carga o la operación actual.' : 'Introduce un nombre de rol válido de hasta 63 bytes UTF-8.'}><button disabled={disabled||!validName(newRole)}>Crear rol</button></Tooltip></form>
      <label>Rol de destino<select aria-label="Rol de destino" disabled={disabled} value={role} onChange={event=>setRole(event.target.value)}><option value="">Selecciona un rol</option>{roles.filter(r=>!r.name.startsWith('pg_')).map(r=><option key={r.name}>{r.name}</option>)}</select></label>
      {selectedRole&&<><p>{selectedRole.login?'LOGIN':'NOLOGIN'} · {selectedRole.superuser?'SUPERUSER':'NOSUPERUSER'} · {selectedRole.createDb?'CREATEDB':'NOCREATEDB'} · {selectedRole.createRole?'CREATEROLE':'NOCREATEROLE'}</p><p>Membresías: {selectedRole.memberships.join(', ')||'Ninguna'}</p>
        <button disabled={disabled} onClick={()=>void perform({kind:'setRoleLogin',name:role,login:!selectedRole.login},`${selectedRole.login?'Impedir':'Permitir'} iniciar sesión con este rol. No cambia la contraseña ni revoca sesiones existentes.`)}>{selectedRole.login?'Desactivar login':'Activar login'}</button>
        <form onSubmit={event=>{event.preventDefault();if(validName(newName)&&newName!==role)void perform({kind:'renameRole',name:role,newName},`Renombrar el rol a ${JSON.stringify(newName)}. Puede invalidar contraseñas MD5; revisa autenticación antes de continuar.`);}}><label>Nuevo nombre de rol<input disabled={disabled} value={newName} onChange={event=>setNewName(event.target.value)}/></label><button disabled={disabled||!validName(newName)||newName===role}>Renombrar rol</button></form>
        <label>Miembro del rol<select aria-label="Miembro del rol" disabled={disabled} value={member} onChange={event=>setMember(event.target.value)}><option value="">Selecciona miembro</option>{roles.filter(r=>r.name!==role&&!r.name.startsWith('pg_')).map(r=><option key={r.name}>{r.name}</option>)}</select></label>
        <button disabled={disabled||!member} onClick={()=>void perform({kind:'grantMembership',name:role,member},`Conceder el rol ${JSON.stringify(role)} a ${JSON.stringify(member)}. Puede ampliar permisos del miembro.`)}>Conceder membresía</button><button disabled={disabled||!member} onClick={()=>void perform({kind:'revokeMembership',name:role,member},`Retirar el rol ${JSON.stringify(role)} de ${JSON.stringify(member)} sin CASCADE.`)}>Revocar membresía</button>
        <label>Tabla de permisos<select aria-label="Tabla de permisos" disabled={disabled} value={tableKey} onChange={event=>setTableKey(event.target.value)}><option value="">Selecciona tabla</option>{tables.map(t=><option key={JSON.stringify([t.schema,t.name])} value={JSON.stringify([t.schema,t.name])}>{t.schema}.{t.name}</option>)}</select></label>
        <label>Privilegio<select aria-label="Privilegio" disabled={disabled} value={privilege} onChange={event=>setPrivilege(event.target.value)}>{['select','insert','update','delete','truncate','references','trigger'].map(value=><option key={value} value={value}>{value.toUpperCase()}</option>)}</select></label>
        {(['grantTable','revokeTable'] as const).map(kind=><button key={kind} disabled={disabled||!selectedTable} onClick={()=>selectedTable&&void perform({kind,name:role,table:{schema:selectedTable.schema,name:selectedTable.name},privilege},`${kind==='grantTable'?'Conceder':'Revocar'} ${privilege.toUpperCase()} en ${qualifiedName(selectedTable)} ${kind==='grantTable'?'a':'de'} ${JSON.stringify(role)}. No cambia propiedad ni permisos del esquema.`)}>{kind==='grantTable'?'Conceder privilegio':'Revocar privilegio'}</button>)}
        <button className="db-danger" disabled={disabled} onClick={()=>void perform({kind:'dropRole',name:role},'Eliminar este rol global del servidor. Se rechazará si conserva objetos o dependencias; no se ejecuta DROP OWNED ni CASCADE.')}>Eliminar rol…</button>
      </>}
      <div className="db-table-scroll"><table className="db-table"><caption>Roles del servidor</caption><thead><tr><th>Rol</th><th>Login</th><th>Superusuario</th><th>Membresías</th></tr></thead><tbody>{roles.filter(r=>r.name.toLocaleLowerCase().includes(search)).map(r=><tr key={r.name}><td>{r.name}</td><td>{r.login?'Sí':'No'}</td><td>{r.superuser?'Sí':'No'}</td><td>{r.memberships.join(', ')||'—'}</td></tr>)}</tbody></table></div>
    </section>
    <section><h3>Vistas, funciones, procedimientos y triggers</h3><p className="db-help">Las definiciones reales se abren en SQL para revisar y editar antes de ejecutar. Los scripts nuevos no se ejecutan automáticamente.</p>
      <button disabled={disabled} onClick={()=>onSql('CREATE OR REPLACE VIEW "public"."nueva_vista" AS\nSELECT 1 AS id;')}>Nueva vista en SQL</button>
      <button disabled={disabled} onClick={()=>onSql('CREATE OR REPLACE FUNCTION "public"."nueva_funcion"() RETURNS integer\nLANGUAGE sql AS $$ SELECT 1; $$;')}>Nueva función en SQL</button>
      {objects.filter(o=>`${o.schema}.${o.name}`.toLocaleLowerCase().includes(search)).map(object=><article key={`${object.kind}:${object.identity}`}><h4>{object.kind} · {object.identity}</h4><details><summary>Ver definición</summary><pre style={{whiteSpace:'pre-wrap',overflowWrap:'anywhere'}}>{object.definition}</pre></details><button disabled={disabled} onClick={()=>onSql(object.definition)}>Editar {object.identity} en SQL</button></article>)}
      {!loading&&!objects.length&&<p>No hay objetos programables visibles.</p>}
    </section>
    <section><h3>Diagrama de relaciones</h3><label>Tabla del diagrama<select aria-label="Tabla del diagrama" disabled={disabled} value={graph} onChange={event=>setGraph(event.target.value)}><option value="">Todas las relaciones</option>{graphTables.map(key=><option value={key} key={key}>{(JSON.parse(key) as string[]).join('.')}</option>)}</select></label>
      {!loading&&!edges.length&&<p>No hay relaciones visibles para esta selección.</p>}
      {edges.map(edge=><article key={JSON.stringify([edge.schema,edge.table,edge.name])}>
        <div className="db-operation-bar"><button disabled={disabled} onClick={()=>onTable({schema:edge.schema,name:edge.table})}>{edge.schema}.{edge.table}</button><span aria-label="Referencia a">→</span><button disabled={disabled} onClick={()=>onTable({schema:edge.targetSchema,name:edge.targetTable})}>{edge.targetSchema}.{edge.targetTable}</button></div>
        <strong>{edge.name}</strong><pre style={{whiteSpace:'pre-wrap',overflowWrap:'anywhere'}}>{edge.definition}</pre><button disabled={disabled} onClick={()=>onTable({schema:edge.schema,name:edge.table})}>Editar relación en tabla de origen</button>
      </article>)}
    </section>
  </section>;
}
