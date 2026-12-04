import { act, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { SqliteWorkspace } from './SqliteWorkspace';
import type { SqliteClient, SqliteColumn, SqliteConnection, SqliteOutcome, SqlitePage } from './client';

const work: SqliteConnection = { id: 'sqlite-one', name: 'work.sqlite', path: '/temp/work.sqlite', readOnly: false };
const second: SqliteConnection = { id: 'sqlite-two', name: 'second.sqlite', path: '/temp/second.sqlite', readOnly: false };
const records = { name: 'records', kind: 'table', strict: false, withoutRowid: false } as const;
const archived = { ...records, name: 'archived' };
const column: SqliteColumn = { name: 'id', declaredType: 'INTEGER', notNull: false, defaultSql: null, primaryKeyOrder: 1, hidden: 0 };
const row: SqlitePage['rows'][number] = [{ kind: 'integer', value: '9223372036854775807' }, { kind: 'null' }];
const page: SqlitePage = { columns: [column, { ...column, name: 'description', primaryKeyOrder: 0 }], schemaVersion: 1, rows: [row], offset: 0, nextOffset: null };
const result: SqliteOutcome = { elapsedMs: 12, statements: [{ rows: [row], columns: ['a', 'b'], affectedRows: null, truncated: false }] };

function setup(override: Partial<SqliteClient> = {}) {
  const client: SqliteClient = {
    open: vi.fn().mockResolvedValue(work), create: vi.fn().mockResolvedValue(second),
    disconnect: vi.fn().mockResolvedValue(undefined),
    catalog: vi.fn().mockResolvedValue([records, archived]), read: vi.fn().mockResolvedValue(page),
    describe: vi.fn().mockResolvedValue({ object: records, columns: page.columns, schemaVersion: 1, indexes: [], triggers: [], foreignKeys: [], sql: 'CREATE TABLE records(id INTEGER PRIMARY KEY, description);' }),
    execute: vi.fn().mockResolvedValue(result), cancel: vi.fn().mockResolvedValue(undefined),
    mutate: vi.fn().mockResolvedValue(1), exportCsv: vi.fn().mockResolvedValue(null),
    importCsv: vi.fn().mockResolvedValue(null), backup: vi.fn().mockResolvedValue(null),
    restore: vi.fn().mockResolvedValue(null), cancelTransfer: vi.fn().mockResolvedValue(undefined),
    profiles: vi.fn().mockResolvedValue([]),
    openProfile: vi.fn().mockResolvedValue(work), saveProfile: vi.fn().mockResolvedValue({ ...work, id: 'profile-one' }),
    removeProfile: vi.fn().mockResolvedValue(undefined), ...override,
  };
  const view = render(<SqliteWorkspace query="" client={client} />);
  return { client, view };
}

async function openFile() {
  fireEvent.click(screen.getByRole('button', { name: 'Abrir archivo…' }));
  await screen.findByRole('heading', { name: work.name });
}
async function openTable(name = /records \(Tabla\)/) {
  await openFile();
  fireEvent.click(await screen.findByRole('button', { name }));
}

describe('SQLite workspace', () => {
  it('honors read-only selection and releases a cancelled file picker', async () => {
    const { client } = setup({ open: vi.fn().mockResolvedValue(null) });
    fireEvent.click(screen.getByLabelText('Solo lectura al abrir'));
    fireEvent.click(screen.getByRole('button', { name: 'Abrir archivo…' }));
    await waitFor(() => expect(client.open).toHaveBeenCalledWith(true));
    await waitFor(() => expect(screen.getByRole('button', { name: 'Abrir archivo…' })).toBeEnabled());
    expect(client.catalog).not.toHaveBeenCalled();
    expect(screen.getByText('Abre o crea una base SQLite')).toBeInTheDocument();
  });

  it('keeps exact cell types and original identities when saving a change', async () => {
    const { client } = setup();
    await openTable();
    expect(await screen.findByText('9223372036854775807')).toBeInTheDocument();
    expect(screen.getByText('NULL')).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: 'Editar fila 1' }));
    fireEvent.change(screen.getByLabelText('Tipo de description'), { target: { value: 'text' } });
    fireEvent.change(screen.getByLabelText('Valor de description'), { target: { value: 'mañana' } });
    fireEvent.click(screen.getByRole('button', { name: 'Guardar registro' }));
    await waitFor(() => expect(client.mutate).toHaveBeenCalledWith({
      id: work.id, object: records.name, schemaVersion: 1, action: 'update', original: row,
      values: { description: { kind: 'text', value: 'mañana' } },
    }));
    expect(await screen.findByText('Registro guardado.')).toBeInTheDocument();
  });

  it('requires row identity and final confirmation for deleting', async () => {
    const mixed: SqlitePage = { ...page, rows: [row, [{ kind: 'null' }, { kind: 'text', value: 'sin clave' }]] };
    const { client } = setup({ read: vi.fn().mockResolvedValue(mixed) });
    await openTable();
    expect(await screen.findByRole('button', { name: 'Editar fila 2' })).toBeDisabled();
    expect(screen.getByRole('button', { name: 'Eliminar fila 2' })).toBeDisabled();
    fireEvent.click(screen.getByRole('button', { name: 'Eliminar fila 1' }));
    const dialog = screen.getByRole('dialog');
    expect(dialog).toHaveTextContent(work.path);
    expect(client.mutate).not.toHaveBeenCalled();
    fireEvent.click(within(dialog).getByRole('button', { name: 'Continuar' }));
    await waitFor(() => expect(client.mutate).toHaveBeenCalledWith({
      id: work.id, object: records.name, schemaVersion: 1, action: 'delete', original: row, confirmation: records.name,
    }));
  });

  it('discards delayed rows after changing the selected table', async () => {
    let release!: (value: SqlitePage) => void;
    const delayed = new Promise<SqlitePage>(resolve => { release = resolve; });
    const read = vi.fn<SqliteClient['read']>().mockReturnValueOnce(delayed)
      .mockResolvedValue({ ...page, rows: [[row[0], { kind: 'text', value: 'Datos de archived' }]] });
    setup({ read });
    await openTable();
    await waitFor(() => expect(read).toHaveBeenCalledWith(expect.objectContaining({ object: records.name })));
    fireEvent.click(screen.getByRole('button', { name: /archived \(Tabla\)/ }));
    await act(async () => release({ ...page, rows: [[row[0], { kind: 'text', value: 'Respuesta obsoleta' }]] }));
    expect(await screen.findByText('Datos de archived')).toBeInTheDocument();
    expect(screen.queryByText('Respuesta obsoleta')).not.toBeInTheDocument();
  });

  it('shows the target before running SQL and cancels the native operation by ID', async () => {
    let complete!: (value: SqliteOutcome) => void;
    const execute = vi.fn<SqliteClient['execute']>().mockReturnValue(new Promise(resolve => { complete = resolve; }));
    const { client } = setup({ execute });
    await openFile();
    fireEvent.click(screen.getByRole('tab', { name: 'SQL' }));
    fireEvent.change(screen.getByLabelText('Editor SQL SQLite'), { target: { value: 'SELECT 9223372036854775807;' } });
    fireEvent.click(screen.getByRole('button', { name: 'Ejecutar script' }));
    const dialog = screen.getByRole('dialog');
    expect(dialog).toHaveTextContent(work.path);
    expect(execute).not.toHaveBeenCalled();
    fireEvent.click(within(dialog).getByRole('button', { name: 'Confirmar y ejecutar' }));
    await waitFor(() => expect(execute).toHaveBeenCalledOnce());
    expect(screen.getByRole('button', { name: `Cerrar ${work.name}` })).toBeDisabled();
    fireEvent.click(screen.getByRole('button', { name: 'Cancelar consulta' }));
    expect(client.cancel).toHaveBeenCalledWith(work.id, execute.mock.calls[0][0].operationId);
    expect(screen.getByRole('status')).toHaveTextContent('Solicitando cancelación');
    await act(async () => complete(result));
    const results = await screen.findByLabelText('Resultado de consulta');
    expect(within(results).getByText('9223372036854775807')).toBeInTheDocument();
  });

  it('keeps each SQL draft when switching open files', async () => {
    setup();
    await openFile();
    fireEvent.click(screen.getByRole('tab', { name: 'SQL' }));
    fireEvent.change(screen.getByLabelText('Editor SQL SQLite'), { target: { value: 'SELECT 123;' } });
    fireEvent.click(screen.getByRole('button', { name: 'Crear archivo…' }));
    await screen.findByRole('heading', { name: second.name });
    fireEvent.click(screen.getByRole('tab', { name: 'SQL' }));
    expect(within(screen.getByRole('tabpanel')).getByLabelText('Editor SQL SQLite')).toHaveValue('');
    fireEvent.change(within(screen.getByRole('tabpanel')).getByLabelText('Editor SQL SQLite'), { target: { value: 'SELECT 456;' } });
    fireEvent.click(screen.getByRole('button', { name: work.name }));
    expect(within(screen.getByRole('tabpanel')).getByLabelText('Editor SQL SQLite')).toHaveValue('SELECT 123;');
  });

  it('previews visual DDL and requires a separate confirmation before execution', async () => {
    const { client } = setup();
    await openFile();
    fireEvent.click(screen.getByRole('tab', { name: 'Estructura' }));
    fireEvent.click(screen.getByRole('button', { name: 'Nueva tabla' }));
    fireEvent.change(screen.getByLabelText('Nombre'), { target: { value: 'nueva"tabla' } });
    fireEvent.change(screen.getByLabelText('Definiciones de columnas y restricciones'), { target: { value: 'id INTEGER PRIMARY KEY' } });
    expect(screen.getByLabelText('Vista previa del SQL')).toHaveTextContent('CREATE TABLE main."nueva""tabla"');
    fireEvent.click(screen.getByRole('button', { name: 'Revisar cambio' }));
    expect(client.execute).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole('button', { name: 'Confirmar y ejecutar' }));
    await waitFor(() => expect(client.execute).toHaveBeenCalledWith(expect.objectContaining({
      id: work.id, confirmation: work.path, schemaOnly: true, sql: 'CREATE TABLE main."nueva""tabla" (\nid INTEGER PRIMARY KEY\n);',
    })));
  });

  it('confirms CSV import against the selected object and reports bytes returned by the adapter', async () => {
    const { client } = setup({ importCsv: vi.fn().mockResolvedValue({ path: '/temp/import.csv', rows: 2, bytes: 73 }) });
    await openTable();
    fireEvent.click(screen.getByRole('tab', { name: 'Archivos' }));
    fireEvent.change(screen.getByLabelText('Formato de importación'), { target: { value: 'plain' } });
    fireEvent.click(screen.getByRole('button', { name: 'Importar CSV…' }));
    expect(screen.getByRole('dialog')).toHaveTextContent(`records en ${work.path}`);
    expect(client.importCsv).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole('button', { name: 'Continuar' }));
    await waitFor(() => expect(client.importCsv).toHaveBeenCalledWith(work.id, records.name, false, expect.any(String)));
    expect(await screen.findByText('Importación completada · 2 filas · 73 bytes · /temp/import.csv')).toBeInTheDocument();
  });

  it('cancels only the active backup and restore operations', async () => {
    let rejectBackup!: (reason: Error) => void;
    let rejectRestore!: (reason: Error) => void;
    const backup = vi.fn<SqliteClient['backup']>().mockReturnValue(new Promise((_, reject) => { rejectBackup = reject; }));
    const restore = vi.fn<SqliteClient['restore']>().mockReturnValue(new Promise((_, reject) => { rejectRestore = reject; }));
    const { client } = setup({ backup, restore });
    await openFile();
    fireEvent.click(screen.getByRole('tab', { name: 'Archivos' }));
    fireEvent.click(screen.getByRole('button', { name: 'Guardar respaldo…' }));
    await waitFor(() => expect(backup).toHaveBeenCalledWith(work.id, expect.any(String)));
    fireEvent.click(screen.getByRole('button', { name: 'Cancelar operación' }));
    expect(client.cancelTransfer).toHaveBeenCalledWith(backup.mock.calls[0][1]);
    await act(async () => rejectBackup(new Error('Respaldo cancelado')));
    expect(await screen.findByRole('alert')).toHaveTextContent('Respaldo cancelado');
    expect(screen.getByRole('button', { name: 'Guardar respaldo…' })).toBeEnabled();

    fireEvent.click(screen.getByRole('button', { name: 'Restaurar en archivo nuevo…' }));
    expect(restore).toHaveBeenCalledWith(expect.any(String));
    expect(restore.mock.calls[0][0]).not.toBe(backup.mock.calls[0][1]);
    fireEvent.click(screen.getByRole('button', { name: 'Cancelar restauración' }));
    expect(client.cancelTransfer).toHaveBeenLastCalledWith(restore.mock.calls[0][0]);
    await act(async () => rejectRestore(new Error('Restauración cancelada')));
    expect(await screen.findByText('Restauración cancelada')).toBeInTheDocument();
    expect(client.disconnect).not.toHaveBeenCalled();
  });
});
