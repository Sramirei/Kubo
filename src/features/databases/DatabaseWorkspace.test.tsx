import { act, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { DatabaseWorkspace } from './DatabaseWorkspace';
import type { DatabaseClient } from './types';

const client = (): DatabaseClient => ({
 structureCatalog:vi.fn().mockResolvedValue({columns:[],indexes:[],constraints:[],editable:true}),structureOperation:vi.fn().mockResolvedValue(undefined),
 rememberConnection:vi.fn().mockResolvedValue([]),reconnectProfile:vi.fn().mockRejectedValue('No credential in fixture'),
 serverCatalog:vi.fn().mockResolvedValue({databases:[{name:'prueba',owner:'test',connectable:true},{name:'otra',owner:'test',connectable:true}],schemas:['public','vacio']}),
 switchDatabase:vi.fn().mockResolvedValue({id:'switched',name:'Prueba',host:'127.0.0.1',port:5432,database:'otra',user:'test',version:'18'}),
 databaseOperation:vi.fn().mockResolvedValue({closedSessionIds:[],error:null}),profiles:vi.fn().mockResolvedValue([]),saveProfile:vi.fn().mockResolvedValue([]),removeProfile:vi.fn().mockResolvedValue([]),
 exportCsv:vi.fn().mockResolvedValue({cancelled:false,rows:1,bytes:40}),previewImport:vi.fn().mockResolvedValue({columns:['nombre'],rows:1,sample:[['Ana']]}),importCsv:vi.fn().mockResolvedValue(1),tableOperation:vi.fn().mockResolvedValue(undefined),
 connect: vi.fn().mockResolvedValue({ id: '1', name: 'Prueba', host: '127.0.0.1', port: 5432, database: 'prueba', user: 'test', version: '18' }),
 disconnect: vi.fn().mockResolvedValue(undefined), catalog: vi.fn().mockResolvedValue([{schema:'public',name:'usuarios',kind:'r'}]),
 describe: vi.fn().mockResolvedValue([]),
 read: vi.fn().mockResolvedValue({columns:[{name:'id',dataType:'integer',nullable:false,defaultValue:null,primaryKey:true,generated:false,typeSql:'pg_catalog.int4'},{name:'nombre',dataType:'text',nullable:true,defaultValue:null,primaryKey:false,generated:false,typeSql:'pg_catalog.text'}],rows:[{cells:[{value:'1',truncated:false},{value:'Ana',truncated:false}],identity:{ctid:'(0,1)',xmin:'123',tableoid:'456'}}],offset:0,hasMore:false,editable:true}),
 mutate: vi.fn().mockResolvedValue(1), execute: vi.fn().mockResolvedValue({results:[{columns:['valor'],rows:[['9007199254740993']],affectedRows:1}],error:null,warning:null,elapsedMs:2,transactionOpen:false,sessionClosed:false}), cancel: vi.fn().mockResolvedValue(undefined),
});
async function connect(api: DatabaseClient) {
 render(<DatabaseWorkspace client={api} query="" />);
 fireEvent.click(screen.getByRole('button',{name:'Nueva conexión'}));
 fireEvent.change(await screen.findByLabelText('Usuario'),{target:{value:'test'}});
 fireEvent.click(screen.getByRole('button',{name:'Conectar'}));
 await screen.findByRole('button',{name:'public.usuarios'});
 fireEvent.click(screen.getByRole('button',{name:'public.usuarios'}));
 await screen.findByText('Ana');
}
describe('database workspace',()=>{
 it('starts without fabricated connections or data',()=>{
  render(<DatabaseWorkspace client={client()} query="" />);
  expect(screen.getByText('No hay conexiones')).toBeInTheDocument();
  expect(screen.queryByText('usuarios')).not.toBeInTheDocument();
 });
 it('connects, browses and saves explicit record changes with the original identity',async()=>{
  const api=client();await connect(api);
  fireEvent.click(screen.getByRole('button',{name:'Editar registro 1'}));
  fireEvent.change(await screen.findByLabelText('nombre'),{target:{value:'Lucía'}});
  fireEvent.click(screen.getByRole('button',{name:'Guardar cambios'}));
  await screen.findByText('Registro guardado.');
  expect(api.mutate).toHaveBeenCalledWith(expect.objectContaining({action:'update',values:{nombre:'Lucía'},identity:{ctid:'(0,1)',xmin:'123',tableoid:'456'}}));
 });
 it('executes SQL explicitly and preserves large numbers as text',async()=>{
  const api=client();await connect(api);
  fireEvent.click(screen.getByRole('tab',{name:'SQL'}));
  await screen.findByRole('button',{name:'Ejecutar'});
  fireEvent.change(screen.getByLabelText('Consulta SQL'),{target:{value:'SELECT 9007199254740993;'}});
  fireEvent.click(screen.getByRole('button',{name:'Ejecutar'}));
  expect(await screen.findByText('9007199254740993')).toBeInTheDocument();
  expect(api.execute).toHaveBeenCalledWith(expect.objectContaining({sql:'SELECT 9007199254740993;'}));
 });
 it('does not show a success message when a concurrent edit is rejected',async()=>{
  const api=client();vi.mocked(api.mutate).mockRejectedValue('El registro cambió. Actualiza.');await connect(api);
  fireEvent.click(screen.getByRole('button',{name:'Editar registro 1'}));
  fireEvent.change(await screen.findByLabelText('nombre'),{target:{value:'Lucía'}});
  fireEvent.click(screen.getByRole('button',{name:'Guardar cambios'}));
  expect(await screen.findByRole('alert')).toHaveTextContent('El registro cambió');
  expect(screen.queryByText('Registro guardado.')).not.toBeInTheDocument();
 });
 it('requires confirmation before deleting a record',async()=>{
  const api=client();await connect(api);
  fireEvent.click(screen.getByRole('button',{name:'Acciones del registro 1'}));
  fireEvent.click(screen.getByRole('menuitem',{name:'Eliminar registro'}));
  await screen.findByRole('dialog');
  expect(api.mutate).not.toHaveBeenCalled();
  fireEvent.click(screen.getByRole('button',{name:'Eliminar registro'}));
  expect(await screen.findByText('Registro eliminado.')).toBeInTheDocument();
  expect(api.mutate).toHaveBeenCalledWith(expect.objectContaining({action:'delete'}));
 });
 it('keeps an edited row until the user confirms a change of object',async()=>{
  const api=client();await connect(api);
  fireEvent.click(screen.getByRole('button',{name:'Editar registro 1'}));
  fireEvent.change(await screen.findByLabelText('nombre'),{target:{value:'Pendiente'}});
  fireEvent.click(screen.getByRole('tab',{name:'SQL'}));
  expect(await screen.findByRole('dialog')).toHaveTextContent('Descartar la edición pendiente');
  fireEvent.click(screen.getByRole('button',{name:'Cancelar'}));
  expect(screen.getByLabelText('nombre')).toHaveValue('Pendiente');
  expect(api.mutate).not.toHaveBeenCalled();
 });

 it('does not reuse editor values for rows with the same ctid in different partitions',async()=>{
  const api=client();const original=await api.read({} as never);
  vi.mocked(api.read).mockResolvedValue({...original,rows:[original.rows[0],{cells:[{value:'2',truncated:false},{value:'Luis',truncated:false}],identity:{ctid:'(0,1)',xmin:'123',tableoid:'789'}}]});
  await connect(api);
  fireEvent.click(screen.getByRole('button',{name:'Editar registro 1'}));
  fireEvent.change(await screen.findByLabelText('nombre'),{target:{value:'Pendiente de Ana'}});
  fireEvent.click(screen.getByRole('button',{name:'Editar registro 2'}));
  await screen.findByRole('dialog');
  fireEvent.click(screen.getByRole('button',{name:'Continuar'}));
  await waitFor(()=>expect(screen.getByLabelText('nombre')).toHaveValue('Luis'));
 });
 it('keeps SQL drafts attached to their own connection',async()=>{
  const api=client();const first=await api.connect({} as never);
  vi.mocked(api.connect).mockResolvedValueOnce(first).mockResolvedValueOnce({...first,id:'2',name:'Otra base',database:'otra'});
  await connect(api);
  fireEvent.click(screen.getByRole('tab',{name:'Estructura'}));
  fireEvent.click(await screen.findByRole('button',{name:'Modificar estructura'}));
  await screen.findByRole('button',{name:'Ejecutar'});
  fireEvent.change(screen.getByLabelText('Consulta SQL'),{target:{value:"SELECT 'solo conexión A';"}});
  fireEvent.click(screen.getByRole('button',{name:'Nueva conexión'}));
  fireEvent.change(await screen.findByLabelText('Usuario'),{target:{value:'test'}});
  fireEvent.click(screen.getByRole('button',{name:'Conectar'}));
  await screen.findByRole('button',{name:/^Otra base/});
  fireEvent.click(screen.getByRole('tab',{name:'SQL'}));
  await screen.findByRole('button',{name:'Ejecutar'});
  expect(screen.getByLabelText('Consulta SQL')).not.toHaveValue(expect.stringContaining('ALTER TABLE'));
  fireEvent.click(screen.getByRole('button',{name:/^Prueba/}));
  await screen.findByRole('tab',{name:'SQL'});
  fireEvent.click(screen.getByRole('tab',{name:'SQL'}));
  await screen.findByRole('button',{name:'Ejecutar'});
  expect(screen.getByLabelText('Consulta SQL')).toHaveValue("SELECT 'solo conexión A';");
 });

 it('prevents opening another connection while a query is running',async()=>{
  const api=client();await connect(api);
  const result=await api.execute({} as never);
  let finish!:(value:typeof result)=>void;
  vi.mocked(api.execute).mockImplementation(()=>new Promise(resolve=>{finish=resolve;}));
  fireEvent.click(screen.getByRole('tab',{name:'SQL'}));
  fireEvent.click(await screen.findByRole('button',{name:'Ejecutar'}));
  expect(screen.getByRole('button',{name:'Nueva conexión'})).toBeDisabled();
  finish(result);
  await screen.findByText('9007199254740993');
  expect(screen.getByRole('button',{name:'Nueva conexión'})).toBeEnabled();
 });

 it('resets pending values when reopening the same row after confirming discard',async()=>{
  const api=client();await connect(api);
  fireEvent.click(screen.getByRole('button',{name:'Editar registro 1'}));
  fireEvent.change(await screen.findByLabelText('nombre'),{target:{value:'Descartar este cambio'}});
  fireEvent.click(screen.getByRole('button',{name:'Editar registro 1'}));
  await screen.findByRole('dialog');
  fireEvent.click(screen.getByRole('button',{name:'Continuar'}));
  await waitFor(()=>expect(screen.getByLabelText('nombre')).toHaveValue('Ana'));
 });

 it('collapses and expands the database tree without losing the current table',async()=>{
  await connect(client());
  const toggle=screen.getByRole('button',{name:'prueba'});
  fireEvent.click(toggle);
  expect(screen.queryByRole('button',{name:'public.usuarios'})).not.toBeInTheDocument();
  expect(screen.getByText('Ana')).toBeInTheDocument();
  fireEvent.click(toggle);
  expect(screen.getByRole('button',{name:'public.usuarios'})).toBeInTheDocument();
 });
 it('removes a connection explicitly without executing SQL or deleting its database',async()=>{
  const api=client();await connect(api);
  fireEvent.click(screen.getByRole('button',{name:'Acciones de la conexión Prueba'}));
  fireEvent.click(screen.getByRole('menuitem',{name:'Eliminar conexión…'}));
  expect(await screen.findByRole('dialog')).toHaveTextContent('No se elimina la base de datos');
  fireEvent.click(screen.getByRole('button',{name:'Continuar'}));
  await screen.findByText('No hay conexiones');
  expect(api.disconnect).toHaveBeenCalledWith('1');
  expect(api.execute).not.toHaveBeenCalled();
  expect(api.tableOperation).not.toHaveBeenCalled();
 });
 it('offers keyboard-accessible contextual table actions',async()=>{
  await connect(client());
  fireEvent.contextMenu(screen.getByRole('button',{name:'public.usuarios'}),{clientX:700,clientY:400});
  const item=await screen.findByRole('menuitem',{name:'Exportar CSV…'});
  fireEvent.click(item);
  expect(await screen.findByRole('button',{name:'Guardar CSV…'})).toBeInTheDocument();
 });

 it('exposes labeled record actions after selecting a row',async()=>{
  await connect(client());
  expect(screen.getByRole('button',{name:'Editar seleccionado'})).toBeDisabled();
  fireEvent.click(screen.getByRole('radio',{name:'Seleccionar registro 1'}));
  await waitFor(()=>expect(screen.getByRole('button',{name:'Editar seleccionado'})).toBeEnabled());
  fireEvent.click(screen.getByRole('button',{name:'Editar seleccionado'}));
  expect(await screen.findByLabelText('nombre')).toHaveValue('Ana');
 });
 it('handles export cancellation as a normal result and exports via the native client',async()=>{
  const api=client();vi.mocked(api.exportCsv).mockResolvedValueOnce({cancelled:true,rows:0,bytes:0}).mockResolvedValueOnce({cancelled:false,rows:120,bytes:3000});
  await connect(api);
  fireEvent.click(screen.getByRole('tab',{name:'Exportar'}));
  fireEvent.click(await screen.findByRole('button',{name:'Guardar CSV…'}));
  expect(await screen.findByText('Exportación cancelada.')).toBeInTheDocument();
  expect(screen.queryByRole('alert')).not.toBeInTheDocument();
  fireEvent.click(screen.getByRole('button',{name:'Guardar CSV…'}));
  expect(await screen.findByText(/CSV guardado: 120 registros/)).toBeInTheDocument();
  expect(api.exportCsv).toHaveBeenCalledWith('1',{schema:'public',name:'usuarios',kind:'r'});
 });
 it('previews a CSV and requires confirmation before importing',async()=>{
  const api=client();await connect(api);
  fireEvent.click(screen.getByRole('tab',{name:'Importar'}));
  const file=new File(['nombre\nAna\n'],'subida.csv',{type:'text/csv'});
  Object.defineProperty(file,'arrayBuffer',{value:async()=>new TextEncoder().encode('nombre\nAna\n').buffer});
  fireEvent.change(await screen.findByLabelText('Archivo CSV'),{target:{files:[file]}});
  const submit=await screen.findByRole('button',{name:'Importar 1 registros'});
  expect(api.importCsv).not.toHaveBeenCalled();
  fireEvent.click(submit);
  expect(await screen.findByRole('dialog')).toHaveTextContent('Insertar 1 registros');
  fireEvent.click(screen.getByRole('button',{name:'Continuar'}));
  expect(await screen.findByText('Importación completada: 1 registros.')).toBeInTheDocument();
  expect(api.importCsv).toHaveBeenCalledWith(expect.objectContaining({connectionId:'1',csv:'nombre\nAna\n'}));
 });
 it('keeps the active connection when removing another connection',async()=>{
  const api=client();const first=await api.connect({} as never);
  vi.mocked(api.connect).mockResolvedValueOnce(first).mockResolvedValueOnce({...first,id:'2',name:'Otra base',database:'otra'});
  await connect(api);
  fireEvent.click(screen.getByRole('button',{name:'Nueva conexión'}));
  fireEvent.change(await screen.findByLabelText('Usuario'),{target:{value:'test'}});
  fireEvent.click(screen.getByRole('button',{name:'Conectar'}));
  await screen.findByRole('button',{name:/^Otra base/});
  fireEvent.click(screen.getByRole('button',{name:'Acciones de la conexión Prueba'}));
  fireEvent.click(screen.getByRole('menuitem',{name:'Eliminar conexión…'}));
  await screen.findByRole('dialog');fireEvent.click(screen.getByRole('button',{name:'Continuar'}));
  await waitFor(()=>expect(screen.queryByRole('button',{name:/^Prueba/})).not.toBeInTheDocument());
  expect(screen.getByRole('button',{name:/^Otra base/})).toHaveAttribute('aria-pressed','true');
  expect(api.disconnect).toHaveBeenCalledWith('1');
 });
 it('uses arrow keys and Escape in the table menu and restores focus',async()=>{
  await connect(client());
  const trigger=screen.getByRole('button',{name:'Acciones de tabla'});
  fireEvent.click(trigger);const menu=await screen.findByRole('menu');
  fireEvent.keyDown(menu,{key:'End'});
  expect(screen.getByRole('menuitem',{name:'Eliminar tabla…'})).toHaveFocus();
  fireEvent.keyDown(menu,{key:'Escape'});
  expect(screen.queryByRole('menu')).not.toBeInTheDocument();expect(trigger).toHaveFocus();
 });
 it('requires the table name before truncating and reloads the table afterwards',async()=>{
  const api=client();await connect(api);
  fireEvent.click(screen.getByRole('button',{name:'Acciones de tabla'}));
  fireEvent.click(screen.getByRole('menuitem',{name:'Vaciar tabla…'}));
  const field=await screen.findByLabelText('Escribe public.usuarios');
  expect(api.tableOperation).not.toHaveBeenCalled();
  expect(screen.getByRole('button',{name:'Continuar'})).toBeDisabled();
  fireEvent.change(field,{target:{value:'public.usuarios'}});
  fireEvent.click(screen.getByRole('button',{name:'Continuar'}));
  expect(await screen.findByText('Tabla vaciada.')).toBeInTheDocument();
  await screen.findByText('Ana');
  expect(api.tableOperation).toHaveBeenCalledWith(expect.objectContaining({operation:'truncate',connectionId:'1'}));
 });
 it('opens insert as a working form rather than an unavailable tab',async()=>{
  await connect(client());fireEvent.click(screen.getByRole('tab',{name:'Insertar'}));
  expect(await screen.findByRole('heading',{name:'Nuevo registro'})).toBeInTheDocument();
  expect(screen.getByRole('button',{name:'Guardar cambios'})).toBeEnabled();
 });

 it('blocks SQL while a maintenance operation is pending',async()=>{
  const api=client();await connect(api);let finish!:()=>void;
  vi.mocked(api.tableOperation).mockImplementation(()=>new Promise(resolve=>{finish=resolve;}));
  fireEvent.click(screen.getByRole('tab',{name:'SQL'}));await screen.findByRole('button',{name:'Ejecutar'});
  fireEvent.click(screen.getByRole('button',{name:'Acciones de tabla'}));fireEvent.click(screen.getByRole('menuitem',{name:'Vaciar tabla…'}));
  fireEvent.change(await screen.findByLabelText('Escribe public.usuarios'),{target:{value:'public.usuarios'}});
  fireEvent.click(screen.getByRole('button',{name:'Continuar'}));
  await waitFor(()=>expect(api.tableOperation).toHaveBeenCalled());
  expect(screen.getByRole('button',{name:'Ejecutar'})).toBeDisabled();
  expect(screen.getByRole('button',{name:'Nueva conexión'})).toBeDisabled();
  finish();await screen.findByText('Tabla vaciada.');
  expect(screen.getByRole('button',{name:'Ejecutar'})).toBeEnabled();
 });
 it('reports a committed drop correctly even when refreshing the catalog fails',async()=>{
  const api=client();await connect(api);vi.mocked(api.catalog).mockRejectedValueOnce('Red no disponible');
  fireEvent.click(screen.getByRole('button',{name:'Acciones de tabla'}));fireEvent.click(screen.getByRole('menuitem',{name:'Eliminar tabla…'}));
  fireEvent.change(await screen.findByLabelText('Escribe public.usuarios'),{target:{value:'public.usuarios'}});
  fireEvent.click(screen.getByRole('button',{name:'Continuar'}));
  await screen.findByText('Objeto eliminado.');
  expect(await screen.findByRole('alert')).toHaveTextContent('La operación se completó');
  expect(screen.queryByRole('button',{name:'public.usuarios'})).not.toBeInTheDocument();
  expect(screen.queryByText('Ana')).not.toBeInTheDocument();
 });
 it('does not leave a blank insert view after failed maintenance',async()=>{
  const api=client();await connect(api);vi.mocked(api.tableOperation).mockRejectedValueOnce('Permisos insuficientes');
  fireEvent.click(screen.getByRole('tab',{name:'Insertar'}));await screen.findByRole('heading',{name:'Nuevo registro'});
  fireEvent.click(screen.getByRole('button',{name:'Acciones de tabla'}));fireEvent.click(screen.getByRole('menuitem',{name:'Vaciar tabla…'}));
  await screen.findByRole('dialog');fireEvent.click(screen.getByRole('button',{name:'Continuar'}));
  fireEvent.change(await screen.findByLabelText('Escribe public.usuarios'),{target:{value:'public.usuarios'}});
  fireEvent.click(screen.getByRole('button',{name:'Continuar'}));
  expect(await screen.findByRole('alert')).toHaveTextContent('Permisos insuficientes');
  expect(screen.getByRole('tab',{name:'Datos'})).toHaveAttribute('aria-selected','true');expect(screen.getByText('Ana')).toBeInTheDocument();
 });
 it('returns to data if a new connection is cancelled after leaving insert',async()=>{
  await connect(client());fireEvent.click(screen.getByRole('tab',{name:'Insertar'}));await screen.findByRole('heading',{name:'Nuevo registro'});
  fireEvent.click(screen.getByRole('button',{name:'Nueva conexión'}));await screen.findByRole('dialog');fireEvent.click(screen.getByRole('button',{name:'Continuar'}));
  await screen.findByLabelText('Usuario');fireEvent.click(await screen.findByRole('button',{name:'Cancelar'}));
  expect(screen.getByRole('tab',{name:'Datos'})).toHaveAttribute('aria-selected','true');expect(screen.getByText('Ana')).toBeInTheDocument();
 });

 it('omits a BY DEFAULT identity value when inserting a new record',async()=>{
  const api=client();const data=await api.read({} as never);
  vi.mocked(api.read).mockResolvedValue({...data,columns:data.columns.map((column,index)=>index===0?{...column,defaultValue:'GENERATED BY DEFAULT AS IDENTITY'}:{...column,nullable:false})});
  await connect(api);fireEvent.click(screen.getByRole('tab',{name:'Insertar'}));
  expect(await screen.findByLabelText('id')).toBeDisabled();
  fireEvent.change(screen.getByLabelText('nombre'),{target:{value:'Laura'}});
  fireEvent.click(screen.getByRole('button',{name:'Guardar cambios'}));await screen.findByText('Registro guardado.');
  expect(api.mutate).toHaveBeenCalledWith(expect.objectContaining({action:'insert',values:{nombre:'Laura'}}));
 });

 it('does not overwrite a SQL draft when a table template is cancelled',async()=>{
  await connect(client());fireEvent.click(screen.getByRole('tab',{name:'SQL'}));await screen.findByRole('button',{name:'Ejecutar'});
  fireEvent.change(screen.getByLabelText('Consulta SQL'),{target:{value:'SELECT trabajo_en_curso;'}});
  fireEvent.click(screen.getByRole('button',{name:'Acciones de tabla'}));fireEvent.click(screen.getByRole('menuitem',{name:'Consulta SELECT'}));
  expect(await screen.findByRole('dialog')).toHaveTextContent('Se reemplazará el borrador SQL');
  fireEvent.click(screen.getByRole('button',{name:'Cancelar'}));
  expect(screen.getByLabelText('Consulta SQL')).toHaveValue('SELECT trabajo_en_curso;');
 });

 it('ignores a late catalog error after removing the active connection',async()=>{
  const api=client();await connect(api);let rejectCatalog!:(error:Error)=>void;
  vi.mocked(api.catalog).mockImplementationOnce(()=>new Promise((_resolve,reject)=>{rejectCatalog=reject;}));
  fireEvent.click(screen.getByRole('tab',{name:'SQL'}));fireEvent.click(await screen.findByRole('button',{name:'Ejecutar'}));
  await screen.findByText('9007199254740993');
  fireEvent.click(screen.getByRole('button',{name:'Acciones de la conexión Prueba'}));fireEvent.click(screen.getByRole('menuitem',{name:'Eliminar conexión…'}));
  await screen.findByRole('dialog');fireEvent.click(screen.getByRole('button',{name:'Continuar'}));await screen.findByText('No hay conexiones');
  await act(async()=>rejectCatalog(new Error('Error de conexión antigua')));
  expect(screen.queryByRole('alert')).not.toBeInTheDocument();
 });

});


describe('database explorer',()=>{
 it('groups empty schemas and filters tables without changing the current data',async()=>{
  await connect(client());
  expect(screen.getByRole('button',{name:'Esquema vacio'})).toBeInTheDocument();
  fireEvent.change(screen.getByRole('searchbox',{name:'Buscar tablas de la conexión'}),{target:{value:'ausente'}});
  expect(screen.queryByRole('button',{name:'public.usuarios'})).not.toBeInTheDocument();
  expect(screen.getByText('Ana')).toBeInTheDocument();
 });
 it('returns from a table to database administration and confirms deletion by name',async()=>{
  const api=client();await connect(api);
  fireEvent.click(screen.getByRole('button',{name:'Resumen de la base prueba'}));
  expect(await screen.findByRole('heading',{name:'Base de datos prueba'})).toBeInTheDocument();
  fireEvent.click(screen.getByRole('tab',{name:'Operaciones'}));
  fireEvent.click(await screen.findByRole('button',{name:'Eliminar base de datos…'}));
  expect(api.databaseOperation).not.toHaveBeenCalled();
  fireEvent.change(await screen.findByLabelText('Escribe prueba'),{target:{value:'prueba'}});
  fireEvent.click(screen.getByRole('button',{name:'Continuar'}));
  await waitFor(()=>expect(api.databaseOperation).toHaveBeenCalledWith({connectionId:'1',database:'prueba',operation:'drop',newName:undefined}));
 });
 it('opens a different database only after a successful connection',async()=>{
  const api=client();await connect(api);
  fireEvent.click(screen.getByRole('button',{name:'Abrir base otra'}));
  await waitFor(()=>expect(api.switchDatabase).toHaveBeenCalledWith('1','otra'));
  await waitFor(()=>expect(api.disconnect).toHaveBeenCalledWith('1'));
 });
});


describe('saved connections and database failures',()=>{
 it('asks Rust to remember an authenticated session without sending a password again',async()=>{
  const api=client();await connect(api);
  expect(api.rememberConnection).toHaveBeenCalledWith('1',expect.any(String));
  expect(api.saveProfile).not.toHaveBeenCalled();
 });
 it('loads saved profiles with a blank password and does not auto-connect',async()=>{
  const api=client();vi.mocked(api.profiles).mockResolvedValue([{id:'saved',name:'Guardada',host:'127.0.0.1',port:5432,database:'prueba',user:'test'}]);
  render(<DatabaseWorkspace client={api} query=""/>);
  fireEvent.click(await screen.findByRole('button',{name:/Guardada.*127/}));
  expect(await screen.findByLabelText('Base de datos')).toHaveValue('prueba');
  expect(screen.getByLabelText('Contraseña')).toHaveValue('');
  expect(api.connect).not.toHaveBeenCalled();
 });
 it('preserves the current table if switching databases fails',async()=>{
  const api=client();vi.mocked(api.switchDatabase).mockRejectedValue('Sin permiso CONNECT');await connect(api);
  fireEvent.click(screen.getByRole('button',{name:'Abrir base otra'}));
  expect(await screen.findByRole('alert')).toHaveTextContent('Sin permiso CONNECT');
  expect(screen.getByText('Ana')).toBeInTheDocument();
  expect(api.disconnect).not.toHaveBeenCalled();
 });
 it('reconciles closed sessions even if PostgreSQL rejects database deletion',async()=>{
  const api=client();vi.mocked(api.databaseOperation).mockResolvedValue({closedSessionIds:['1'],error:'Hay conexiones externas activas'});await connect(api);
  fireEvent.click(screen.getByRole('button',{name:'Resumen de la base prueba'}));
  fireEvent.click(await screen.findByRole('button',{name:'Operaciones de base de datos'}));
  fireEvent.click(await screen.findByRole('button',{name:'Eliminar base de datos…'}));
  fireEvent.change(await screen.findByLabelText('Escribe prueba'),{target:{value:'prueba'}});
  fireEvent.click(screen.getByRole('button',{name:'Continuar'}));
  expect(await screen.findByRole('alert')).toHaveTextContent('Hay conexiones externas activas');
  expect(screen.queryByText('Ana')).not.toBeInTheDocument();
  expect(api.removeProfile).not.toHaveBeenCalled();
 });
});


it('disconnects while retaining the saved profile',async()=>{
 const api=client();vi.mocked(api.rememberConnection).mockImplementation(async (_id,id)=>[{id,name:'Prueba',host:'127.0.0.1',port:5432,database:'prueba',user:'test',autoConnect:true}]);vi.mocked(api.profiles).mockResolvedValue([{id:'saved',name:'Prueba',host:'127.0.0.1',port:5432,database:'prueba',user:'test'}]);
 await connect(api);
 fireEvent.click(screen.getByRole('button',{name:'Desconectar'}));
 fireEvent.click(await screen.findByRole('button',{name:'Continuar'}));
 await waitFor(()=>expect(api.disconnect).toHaveBeenCalledWith('1'));
 expect(api.removeProfile).not.toHaveBeenCalled();
 await waitFor(()=>expect(screen.queryByText('Ana')).not.toBeInTheDocument());
 expect(screen.getByRole('button',{name:/Prueba.*127/})).toBeInTheDocument();
});

it('does not overwrite a newly saved profile with a late startup response',async()=>{
 const api=client();let resolve!: (profiles:[])=>void;
 vi.mocked(api.profiles).mockReturnValue(new Promise(done=>{resolve=done;}));
 vi.mocked(api.rememberConnection).mockImplementation(async (_id,id)=>[{id,name:'Prueba',host:'127.0.0.1',port:5432,database:'prueba',user:'test',autoConnect:true}]);
 await connect(api);
 fireEvent.click(screen.getByRole('button',{name:'Desconectar'}));
 fireEvent.click(await screen.findByRole('button',{name:'Continuar'}));
 await waitFor(()=>expect(screen.queryByText('Ana')).not.toBeInTheDocument());
 expect(screen.getByRole('button',{name:/Prueba.*127/})).toBeInTheDocument();
 await act(async()=>resolve([]));
 expect(screen.getByRole('button',{name:/Prueba.*127/})).toBeInTheDocument();
});
it('keeps an unsaved record when an owned service connection is cancelled',async()=>{
 const api=client();await connect(api);fireEvent.click(screen.getByRole('button',{name:'Editar registro 1'}));
 fireEvent.change(await screen.findByLabelText('nombre'),{target:{value:'Edición pendiente'}});
 act(()=>window.dispatchEvent(new CustomEvent('kubo:owned-service-connection',{detail:{id:'a'.repeat(32),name:'Propia',kind:'postgres',port:55439,user:'qa'}})));
 expect(await screen.findByText('¿Descartar la edición pendiente de este registro?')).toBeInTheDocument();
 const dialog=screen.getByRole('dialog',{name:'Confirmar operación'});fireEvent.click(within(dialog).getByRole('button',{name:'Cancelar'}));
 expect(screen.queryByRole('dialog',{name:'Nueva conexión'})).not.toBeInTheDocument();expect(screen.getByLabelText('nombre')).toHaveValue('Edición pendiente');expect(api.connect).toHaveBeenCalledTimes(1);
});
