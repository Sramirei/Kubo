import { fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { StructureCreator, StructureEditor } from './StructureEditor';
import type { StructureCatalog } from './StructureEditor';
const table = { schema: 'public', name: 'people' };
const catalog: StructureCatalog = {
  editable: true,
  columns: [{ name: 'id', dataType: 'integer', typeSql: 'int4', nullable: false, defaultValue: null, generated: false, primaryKey: true }],
  indexes: [
    { name: 'people_pkey', definition: 'CREATE UNIQUE INDEX people_pkey ON people(id)', unique: true, primary: true, valid: true, constraintBacked: true },
    { name: 'people_idx', definition: 'CREATE INDEX people_idx ON people(id)', unique: false, primary: false, valid: true, constraintBacked: false },
  ],
  constraints: [{ name: 'child_fk', kind: 'f', definition: 'FOREIGN KEY (parent) REFERENCES people(id)', schema: 'public', table: 'child', referencedSchema: 'public', referencedTable: 'people', validated: true }],
};
function props() { return { connectionId: '1', table, onDescribe: vi.fn().mockResolvedValue(catalog), onMutate: vi.fn().mockResolvedValue(undefined), confirm: vi.fn().mockResolvedValue(true) }; }
async function ready() { await screen.findByRole('button', { name: 'Renombrar id' }); }
describe('PostgreSQL structure editor', () => {
  it('shows real callback indexes and inbound constraints and protects constraint indexes', async () => {
    render(<StructureEditor {...props()} />); await ready();
    expect(screen.getByText('public.child · child_fk')).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: /Eliminar índice people_pkey/ })).not.toBeInTheDocument();
    expect(screen.getByRole('button', { name: /Eliminar índice people_idx/ })).toBeEnabled();
  });
  it('does not mutate when destructive confirmation is declined', async () => {
    const p = props(); p.confirm.mockResolvedValue(false); render(<StructureEditor {...p} />); await ready();
    fireEvent.click(screen.getByRole('button', { name: /Eliminar columna id/ }));
    await waitFor(() => expect(p.confirm).toHaveBeenCalledWith(expect.stringContaining('no se puede deshacer'), 'public.people.id'));
    expect(p.onMutate).not.toHaveBeenCalled();
  });
  it('sends typed destructive index action and refreshes after success', async () => {
    const p = props(); render(<StructureEditor {...p} />); await ready();
    fireEvent.click(screen.getByRole('button', { name: /Eliminar índice people_idx/ }));
    await waitFor(() => expect(p.onMutate).toHaveBeenCalledWith({ connectionId: '1', table, action: { kind: 'dropIndex', name: 'people_idx' }, confirmation: 'public.people_idx' }));
    await waitFor(() => expect(p.onDescribe).toHaveBeenCalledTimes(2));
  });
  it('renames columns and reports server permission errors without showing success', async () => {
    const p = props(); p.onMutate.mockRejectedValue('El usuario no tiene permisos (42501).'); render(<StructureEditor {...p} />); await ready();
    fireEvent.click(screen.getByRole('button', { name: 'Renombrar id' }));
    fireEvent.change(screen.getByLabelText('Nuevo nombre de columna'), { target: { value: 'identifier' } });
    fireEvent.click(screen.getByRole('button', { name: 'Aplicar nombre' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('42501');
    expect(p.onMutate).toHaveBeenCalledWith({ connectionId: '1', table, action: { kind: 'renameColumn', name: 'id', newName: 'identifier' } });
    expect(screen.queryByText('Cambio aplicado en PostgreSQL.')).not.toBeInTheDocument();
  });
  it('confirms nullability changes, sends the exact target and reloads the catalog', async () => {
    const p = props();
    p.onDescribe.mockResolvedValue({ ...catalog, columns: [...catalog.columns, { ...catalog.columns[0], name: 'note', primaryKey: false, nullable: true }] });
    render(<StructureEditor {...p} />); await ready();
    fireEvent.click(screen.getByRole('button', { name: 'Exigir valor en note' }));
    await waitFor(() => expect(p.onMutate).toHaveBeenCalledWith({ connectionId: '1', table, action: { kind: 'setNullable', name: 'note', nullable: false }, confirmation: 'public.people.note' }));
    expect(p.confirm).toHaveBeenCalledWith(expect.stringContaining('NULL'), 'public.people.note');
    await waitFor(() => expect(p.onDescribe).toHaveBeenCalledTimes(2));
    expect(screen.getByRole('status')).toHaveTextContent('Cambio aplicado');
  });
  it('allows cancelling a nullability change and reports failure without optimistic column changes', async () => {
    const p = props();
    p.onDescribe.mockResolvedValue({ ...catalog, columns: [...catalog.columns, { ...catalog.columns[0], name: 'note', primaryKey: false, nullable: false }] });
    p.confirm.mockResolvedValueOnce(false);
    render(<StructureEditor {...p} />); await ready();
    fireEvent.click(screen.getByRole('button', { name: 'Permitir NULL en note' }));
    await waitFor(() => expect(screen.getByRole('button', { name: 'Permitir NULL en note' })).toBeEnabled());
    expect(p.onMutate).not.toHaveBeenCalled();
    p.onMutate.mockRejectedValue('No se pudo aplicar el cambio (23502).');
    fireEvent.click(screen.getByRole('button', { name: 'Permitir NULL en note' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('23502');
    expect(screen.getByRole('button', { name: 'Permitir NULL en note' })).toBeEnabled();
    expect(screen.queryByText('Cambio aplicado en PostgreSQL.')).not.toBeInTheDocument();
  });
  it('protects primary key and identity nullability', async () => {
    const p = props();
    const columns = [...catalog.columns, { ...catalog.columns[0], name: 'seq', primaryKey: false, defaultValue: 'GENERATED BY DEFAULT AS IDENTITY' }];
    p.onDescribe.mockResolvedValue({ ...catalog, columns });
    render(<StructureEditor {...p} />); await ready();
    expect(screen.getByRole('button', { name: 'Permitir NULL en id' })).toBeDisabled();
    expect(screen.getByRole('button', { name: 'Permitir NULL en seq' })).toBeDisabled();
  });
  it('requires an explicit target type and confirms typed modifiers before applying', async () => {
    const p = props(); render(<StructureEditor {...p} />); await ready();
    fireEvent.click(screen.getByRole('button', { name: 'Editar tipo y default de id' }));
    expect(screen.getByRole('button', { name: 'Aplicar tipo' })).toBeDisabled();
    fireEvent.change(screen.getByLabelText('Nuevo tipo'), { target: { value: 'numeric' } });
    fireEvent.change(screen.getByLabelText('Nueva precisión'), { target: { value: '12' } });
    fireEvent.change(screen.getByLabelText('Nueva escala'), { target: { value: '13' } });
    expect(screen.getByRole('button', { name: 'Aplicar tipo' })).toBeDisabled();
    fireEvent.change(screen.getByLabelText('Nueva escala'), { target: { value: '2' } });
    fireEvent.click(screen.getByRole('button', { name: 'Aplicar tipo' }));
    await waitFor(() => expect(p.onMutate).toHaveBeenCalledWith({ connectionId: '1', table, action: { kind: 'setColumnType', name: 'id', dataType: { kind: 'numeric', precision: 12, scale: 2 } }, confirmation: 'public.people.id' }));
    expect(p.confirm).toHaveBeenCalledWith(expect.stringContaining('redondear'), 'public.people.id');
    await screen.findByText('Cambio aplicado en PostgreSQL.');
    expect(screen.queryByLabelText('Nuevo tipo')).not.toBeInTheDocument();
  });
  it('preserves an empty literal default, cancels changes and keeps errors retryable', async () => {
    const p = props(); p.confirm.mockResolvedValueOnce(false);
    render(<StructureEditor {...p} />); await ready();
    fireEvent.click(screen.getByRole('button', { name: 'Editar tipo y default de id' }));
    expect(screen.getByRole('button', { name: 'Aplicar predeterminado' })).toBeDisabled();
    fireEvent.change(screen.getByLabelText('Nuevo predeterminado'), { target: { value: 'literal' } });
    fireEvent.click(screen.getByRole('button', { name: 'Aplicar predeterminado' }));
    await waitFor(() => expect(screen.getByRole('button', { name: 'Aplicar predeterminado' })).toBeEnabled());
    expect(p.onMutate).not.toHaveBeenCalled();
    p.onMutate.mockRejectedValue('Tipo incompatible (42804).');
    fireEvent.click(screen.getByRole('button', { name: 'Aplicar predeterminado' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('42804');
    expect(p.onMutate).toHaveBeenCalledWith({ connectionId: '1', table, action: { kind: 'setColumnDefault', name: 'id', value: { kind: 'literal', value: '' } }, confirmation: 'public.people.id' });
    expect(screen.getByLabelText('Valor literal')).toHaveValue('');
    expect(screen.queryByText('Cambio aplicado en PostgreSQL.')).not.toBeInTheDocument();
  });
  it.each(['null', 'currentDate', 'currentTimestamp', 'remove'])('submits the selected default mode %s without parsing catalog SQL', async mode => {
    const p = props(); render(<StructureEditor {...p} />); await ready();
    fireEvent.click(screen.getByRole('button', { name: 'Editar tipo y default de id' }));
    fireEvent.change(screen.getByLabelText('Nuevo predeterminado'), { target: { value: mode } });
    fireEvent.click(screen.getByRole('button', { name: 'Aplicar predeterminado' }));
    await waitFor(() => expect(p.onMutate).toHaveBeenCalledWith(expect.objectContaining({ action: mode === 'remove' ? { kind: 'dropColumnDefault', name: 'id' } : { kind: 'setColumnDefault', name: 'id', value: { kind: mode } } })));
  });
  it('protects generated and identity column settings and enforces the literal byte limit', async () => {
    const p = props(); p.onDescribe.mockResolvedValue({ ...catalog, columns: [...catalog.columns,
      { ...catalog.columns[0], name: 'seq', defaultValue: 'GENERATED BY DEFAULT AS IDENTITY' },
      { ...catalog.columns[0], name: 'computed', generated: true }] });
    render(<StructureEditor {...p} />); await ready();
    expect(screen.getByRole('button', { name: 'Editar tipo y default de seq' })).toBeDisabled();
    expect(screen.getByRole('button', { name: 'Editar tipo y default de computed' })).toBeDisabled();
    fireEvent.click(screen.getByRole('button', { name: 'Editar tipo y default de id' }));
    fireEvent.change(screen.getByLabelText('Nuevo predeterminado'), { target: { value: 'literal' } });
    fireEvent.change(screen.getByLabelText('Valor literal'), { target: { value: 'é'.repeat(4097) } });
    expect(screen.getByRole('button', { name: 'Aplicar predeterminado' })).toBeDisabled();
  });
  it('does not carry column settings to another table or treat a catalog expression as a literal', async () => {
    const p = props(); p.onDescribe.mockResolvedValue({ ...catalog, columns: [{ ...catalog.columns[0], defaultValue: "nextval('counter'::regclass)" }] });
    const view = render(<StructureEditor {...p} />); await ready();
    fireEvent.click(screen.getByRole('button', { name: 'Editar tipo y default de id' }));
    expect(within(screen.getByRole('region', { name: 'Editar columna id' })).getByText("nextval('counter'::regclass)")).toBeInTheDocument();
    fireEvent.change(screen.getByLabelText('Nuevo predeterminado'), { target: { value: 'literal' } });
    expect(screen.getByLabelText('Valor literal')).toHaveValue('');
    fireEvent.change(screen.getByLabelText('Valor literal'), { target: { value: 'not for the other table' } });
    view.rerender(<StructureEditor {...p} table={{ schema: 'public', name: 'other' }} />); await ready();
    expect(screen.queryByLabelText('Valor literal')).not.toBeInTheDocument();
    expect(p.onMutate).not.toHaveBeenCalled();
  });
  it('locks column settings for read-only catalogs', async () => {
    const p = props(); p.onDescribe.mockResolvedValue({ ...catalog, editable: false });
    render(<StructureEditor {...p} />); await ready();
    expect(screen.getByRole('button', { name: 'Editar tipo y default de id' })).toBeDisabled();
  });
  it('adds parameterized type metadata and creates composite indexes in selection order', async () => {
    const p = props();
    p.onDescribe.mockResolvedValue({ ...catalog, columns: [...catalog.columns, { ...catalog.columns[0], name: 'code', primaryKey: false }] });
    render(<StructureEditor {...p} />); await ready();
    fireEvent.change(screen.getByLabelText('Nombre de columna'), { target: { value: 'price' } });
    fireEvent.change(screen.getByLabelText('Tipo de columna'), { target: { value: 'numeric' } });
    fireEvent.change(screen.getByLabelText('Precisión'), { target: { value: '12' } });
    fireEvent.change(screen.getByLabelText('Escala'), { target: { value: '2' } });
    fireEvent.click(screen.getByRole('button', { name: 'Añadir columna' }));
    await waitFor(() => expect(p.onMutate).toHaveBeenCalledWith(expect.objectContaining({ action: { kind: 'addColumn', column: { name: 'price', dataType: { kind: 'numeric', precision: 12, scale: 2 }, nullable: true, identity: false, primaryKey: false } } })));
    await waitFor(() => expect(screen.getByRole('button', { name: 'Actualizar estructura' })).toBeEnabled());
    fireEvent.change(screen.getByLabelText('Nombre del índice'), { target: { value: 'id_index' } });
    const selection = within(screen.getByRole('group', { name: 'Columnas, en orden de selección' }));
    fireEvent.click(selection.getByLabelText('code'));
    fireEvent.click(selection.getByLabelText('id'));
    fireEvent.click(screen.getByRole('button', { name: 'Crear índice' }));
    await waitFor(() => expect(p.onMutate).toHaveBeenCalledWith(expect.objectContaining({ action: { kind: 'createIndex', name: 'id_index', columns: ['code', 'id'], unique: false } })));
  });
  it('disables edits when permissions or relation kind forbid them', async () => {
    const p = props(); p.onDescribe.mockResolvedValue({ ...catalog, editable: false }); render(<StructureEditor {...p} />); await ready();
    expect(screen.getByRole('button', { name: 'Renombrar id' })).toBeDisabled();
    expect(screen.getByRole('button', { name: 'Permitir NULL en id' })).toBeDisabled();
    expect(screen.getByRole('button', { name: /Eliminar índice people_idx/ })).toBeDisabled();
  });
  it('does not display a late catalog from a previously selected table', async () => {
    let finish!: (value: StructureCatalog) => void;
    const p = props(); p.onDescribe.mockImplementationOnce(() => new Promise(resolve => { finish = resolve; }));
    const view = render(<StructureEditor {...p} />);
    await waitFor(() => expect(p.onDescribe).toHaveBeenCalledTimes(1));
    view.rerender(<StructureEditor {...p} table={{ schema: 'other', name: 'new' }} />); await ready();
    finish({ ...catalog, columns: [] });
    await waitFor(() => expect(screen.getByRole('button', { name: 'Renombrar id' })).toBeInTheDocument());
    expect(screen.getByText('Estructura de other.new')).toBeInTheDocument();
  });
  it('keeps failed catalog reads visible and retryable', async () => {
    const p = props(); p.onDescribe.mockRejectedValueOnce('Sin conexión.'); render(<StructureEditor {...p} />);
    expect(await screen.findByRole('alert')).toHaveTextContent('Sin conexión.');
    fireEvent.click(screen.getByRole('button', { name: 'Actualizar estructura' })); await ready();
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
  });
});
describe('structure creation', () => {
  it('creates a schema even with no selected table', async () => {
    const mutate = vi.fn().mockResolvedValue(undefined); render(<StructureCreator connectionId="1" schema="public" onMutate={mutate} />);
    fireEvent.change(screen.getByLabelText('Nombre del esquema'), { target: { value: 'new_schema' } }); fireEvent.click(screen.getByRole('button', { name: 'Crear esquema' }));
    await waitFor(() => expect(mutate).toHaveBeenCalledWith({ connectionId: '1', table: { schema: 'new_schema', name: '' }, action: { kind: 'createSchema' } }));
  });
  it('creates a typed identity primary key and validates duplicate column names', async () => {
    const mutate = vi.fn().mockResolvedValue(undefined); render(<StructureCreator connectionId="1" schema="public" onMutate={mutate} />);
    fireEvent.change(screen.getByLabelText('Nombre de tabla'), { target: { value: 'created' } });
    fireEvent.change(screen.getByLabelText('Nombre de columna'), { target: { value: 'id' } }); fireEvent.change(screen.getByLabelText('Tipo de columna'), { target: { value: 'integer' } });
    fireEvent.click(screen.getByLabelText('Clave primaria')); fireEvent.click(screen.getByLabelText('Autogenerar IDENTITY'));
    expect(screen.getByLabelText('Admite NULL')).toBeDisabled();
    fireEvent.click(screen.getByRole('button', { name: 'Otra columna' }));
    fireEvent.change(screen.getAllByLabelText('Nombre de columna')[1], { target: { value: 'id' } });
    expect(screen.getByRole('button', { name: 'Crear tabla' })).toBeDisabled();
    fireEvent.change(screen.getAllByLabelText('Nombre de columna')[1], { target: { value: 'note' } });
    fireEvent.click(screen.getByRole('button', { name: 'Crear tabla' }));
    await waitFor(() => expect(mutate).toHaveBeenCalledWith(expect.objectContaining({ action: { kind: 'createTable', columns: [expect.objectContaining({ name: 'id', primaryKey: true, identity: true, nullable: false }), expect.objectContaining({ name: 'note' })] } })));
  });
});
