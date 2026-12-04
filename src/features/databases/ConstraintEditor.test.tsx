import { fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { expect, it, vi } from 'vitest';
import { StructureEditor } from './StructureEditor';
import type { StructureCatalog } from './StructureEditor';
const table = { schema: 'public', name: 'child' };
const columns = ['id','parent_id','other'].map(name => ({ name, dataType: 'integer', typeSql: 'pg_catalog.int4', nullable: true, defaultValue: null, primaryKey: false, generated: false }));
const catalog: StructureCatalog = { columns, indexes: [], constraints: [], editable: true };
function setup(extra: Partial<StructureCatalog> = {}, accepted = true) {
  const mutate = vi.fn().mockResolvedValue(undefined), confirm = vi.fn().mockResolvedValue(accepted);
  const describe = vi.fn().mockResolvedValue({ ...catalog, ...extra });
  render(<StructureEditor connectionId="qa" table={table} tables={[{ ...table,kind:'r' },{ schema:'public',name:'parent',kind:'r' }]} onDescribe={describe} onMutate={mutate} confirm={confirm} />);
  return { mutate, confirm, describe };
}
it('creates composite constraints in selected order with confirmation', async () => {
  const p = setup();
  fireEvent.click(await screen.findByRole('button', { name: 'Nueva restricción' }));
  fireEvent.change(screen.getByLabelText('Nombre de restricción'), { target: { value: 'two_keys' } });
  const selection = within(screen.getByRole('group', { name: 'Columnas de origen en orden' }));
  fireEvent.click(selection.getByLabelText('other')); fireEvent.click(selection.getByLabelText('id'));
  fireEvent.click(screen.getByRole('button', { name: 'Crear restricción' }));
  await waitFor(() => expect(p.mutate).toHaveBeenCalledWith({ connectionId:'qa', table, action:{kind:'addConstraint',constraint:{kind:'unique',name:'two_keys',columns:['other','id']}},confirmation:'public.child.two_keys' }));
});
it('loads foreign columns, requires matching pairs and preserves explicit referential actions', async () => {
  const p = setup();
  fireEvent.click(await screen.findByRole('button', { name: 'Nueva restricción' }));
  fireEvent.change(screen.getByLabelText('Nombre de restricción'), { target: { value: 'parent_fk' } });
  fireEvent.change(screen.getByRole('combobox', { name: 'Tipo de restricción' }), { target: { value: 'foreignKey' } });
  fireEvent.click(within(screen.getByRole('group', { name: 'Columnas de origen en orden' })).getByLabelText('parent_id'));
  fireEvent.change(screen.getByRole('combobox', { name: 'Tabla referenciada' }), { target: { value: '["public","parent"]' } });
  await waitFor(() => expect(p.describe).toHaveBeenCalledWith('qa', {schema:'public',name:'parent'}));
  const reference = within(screen.getByRole('group', { name: 'Columnas de destino en orden' }));
  fireEvent.click(await reference.findByLabelText('id'));
  fireEvent.change(screen.getByRole('combobox', { name: 'Al eliminar referencia' }), { target: { value: 'cascade' } });
  fireEvent.click(screen.getByRole('button', { name: 'Crear restricción' }));
  await waitFor(() => expect(p.mutate).toHaveBeenCalledWith(expect.objectContaining({ action:{kind:'addConstraint',constraint:{kind:'foreignKey',name:'parent_fk',columns:['parent_id'],referencedTable:{schema:'public',name:'parent'},referencedColumns:['id'],onDelete:'cascade',onUpdate:'noAction'}} })));
  expect(p.confirm).toHaveBeenCalledWith(expect.stringContaining('CASCADE'), 'public.child.parent_fk');
});
it('uses typed CHECK operands and cancels before sending a mutation', async () => {
  const p = setup({}, false);
  fireEvent.click(await screen.findByRole('button', { name: 'Nueva restricción' }));
  fireEvent.change(screen.getByLabelText('Nombre de restricción'), { target: { value: 'positive' } });
  fireEvent.change(screen.getByRole('combobox', { name: 'Tipo de restricción' }), { target: { value: 'check' } });
  fireEvent.change(screen.getByRole('combobox', { name: 'Columna CHECK' }), { target: { value: 'id' } });
  fireEvent.change(screen.getByRole('combobox', { name: 'Comparación CHECK' }), { target: { value: 'greater' } });
  fireEvent.change(screen.getByLabelText('Literal CHECK'), { target: { value: '0' } });
  fireEvent.click(screen.getByRole('button', { name: 'Crear restricción' }));
  await waitFor(() => expect(p.confirm).toHaveBeenCalled()); expect(p.mutate).not.toHaveBeenCalled();
});
it('offers lifecycle actions only for constraints owned by the selected table', async () => {
  const own = { name:'rule',kind:'c',definition:'CHECK (id>0)',schema:'public',table:'child',referencedSchema:null,referencedTable:null,validated:false };
  const p=setup({ constraints:[own,{...own,name:'incoming_fk',table:'other',kind:'f',referencedSchema:'public',referencedTable:'child'}] });
  expect(await screen.findByRole('button', { name: 'Validar restricción rule' })).toBeEnabled();
  expect(screen.queryByRole('button', { name: 'Eliminar restricción incoming_fk…' })).not.toBeInTheDocument();
  fireEvent.click(screen.getByRole('button', { name: 'Eliminar restricción rule…' }));
  await waitFor(() => expect(p.mutate).toHaveBeenCalledWith({ connectionId:'qa',table,action:{kind:'dropConstraint',name:'rule'},confirmation:'public.child.rule' }));
});

it('does not reload reference columns when opening a confirmation', async () => {
  let finish!: (accepted: boolean) => void;
  const mutate = vi.fn().mockResolvedValue(undefined);
  const confirm = vi.fn(() => new Promise<boolean>(resolve => { finish = resolve; }));
  const describe = vi.fn().mockResolvedValue(catalog);
  render(<StructureEditor connectionId="qa" table={table} tables={[{schema:'public',name:'parent',kind:'r'}]} onDescribe={describe} onMutate={mutate} confirm={confirm} />);
  fireEvent.click(await screen.findByRole('button', { name: 'Nueva restricción' }));
  fireEvent.change(screen.getByLabelText('Nombre de restricción'), { target:{value:'fk'} });
  fireEvent.change(screen.getByRole('combobox',{name:'Tipo de restricción'}), {target:{value:'foreignKey'}});
  fireEvent.click(within(screen.getByRole('group',{name:'Columnas de origen en orden'})).getByLabelText('parent_id'));
  fireEvent.change(screen.getByRole('combobox',{name:'Tabla referenciada'}), {target:{value:'["public","parent"]'}});
  fireEvent.click(await within(screen.getByRole('group',{name:'Columnas de destino en orden'})).findByLabelText('id'));
  expect(describe).toHaveBeenCalledTimes(2);
  fireEvent.click(screen.getByRole('button',{name:'Crear restricción'}));
  await waitFor(() => expect(confirm).toHaveBeenCalled());
  expect(describe).toHaveBeenCalledTimes(2);
  finish(false);
  await waitFor(() => expect(screen.getByRole('button',{name:'Crear restricción'})).toBeEnabled());
  expect(describe).toHaveBeenCalledTimes(2);
});
it('starts a fresh replace form for a constraint literally named new', async () => {
  setup({constraints:[{name:'new',kind:'c',definition:'CHECK (id>0)',schema:'public',table:'child',referencedSchema:null,referencedTable:null,validated:true}]});
  fireEvent.click(await screen.findByRole('button',{name:'Nueva restricción'}));
  fireEvent.change(screen.getByLabelText('Nombre de restricción'),{target:{value:'draft'}});
  fireEvent.click(screen.getByRole('button',{name:'Editar restricción new'}));
  expect(screen.getByLabelText('Nombre de restricción')).toHaveValue('new');
  expect(screen.getByRole('button',{name:'Reemplazar restricción'})).toBeDisabled();
});
