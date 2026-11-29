import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { DatabaseWorkspace } from './DatabaseWorkspace';
import type { DatabaseClient } from './types';

const client = (): DatabaseClient => ({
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
  fireEvent.click(screen.getByRole('button',{name:'Eliminar registro 1'}));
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
  await screen.findByRole('button',{name:/Otra base/});
  fireEvent.click(screen.getByRole('tab',{name:'SQL'}));
  await screen.findByRole('button',{name:'Ejecutar'});
  expect(screen.getByLabelText('Consulta SQL')).not.toHaveValue(expect.stringContaining('ALTER TABLE'));
  fireEvent.click(screen.getByRole('button',{name:/Prueba/}));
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

});
