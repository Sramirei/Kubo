import { act, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { vi, it, expect } from 'vitest';
import { MysqlWorkspace } from './MysqlWorkspace';
import type { MysqlClient, MysqlConnection, MysqlPage, MysqlQueryOutcome, MysqlStructure } from './client';

const connection: MysqlConnection = {
  id: 'mysql-1', name: 'Servidor QA', host: '127.0.0.1', port: 3306, database: 'qa',
  user: 'tester', product: 'MariaDB', version: '10.4.28-MariaDB',
};
const second = { ...connection, id: 'mysql-2', name: 'Segundo servidor' };
const structure: MysqlStructure = {
  kind: 'BASE TABLE', engine: 'InnoDB', editable: true, primaryKey: ['id'],
  columns: [
    { name: 'id', dataType: 'bigint', columnType: 'bigint unsigned', nullable: false, defaultValue: null, extra: '' },
    { name: 'note', dataType: 'varchar', columnType: 'varchar(60)', nullable: true, defaultValue: null, extra: '' },
  ],
  indexes: [{ name: 'PRIMARY', unique: true, method: 'BTREE', columns: ['id'] }],
  constraints: [],
};
const firstPage: MysqlPage = {
  structure, rows: [[{ kind: 'unsigned', value: '18446744073709551615' }, { kind: 'null' }]],
  nextOffset: 1,
};
const complete: MysqlQueryOutcome = {
  status: 'completed', elapsedMs: 2, truncated: false, error: null, results: [
    { columns: ['test'], rows: [[{ kind: 'text', value: 'Consulta A completada' }]], affectedRows: '0', truncated: false },
  ],
};

function mockClient() {
  return {
    users: vi.fn<MysqlClient['users']>().mockResolvedValue([
      { user: 'tester', host: 'localhost', current: true, protected: false },
      { user: 'app', host: 'localhost', current: false, protected: false },
    ]),
    grants: vi.fn<MysqlClient['grants']>().mockResolvedValue(['GRANT USAGE ON *.* TO `app`@`localhost`']),
    userOperation: vi.fn<MysqlClient['userOperation']>().mockResolvedValue(undefined),
    server: vi.fn<MysqlClient['server']>().mockResolvedValue({
      processes: [{ id: '42', user: 'app', host: 'localhost', database: 'qa', command: 'Sleep', seconds: '3', state: null, query: null, own: false }],
      variables: [['max_connections', '151'], ['version', '10.11']], status: [['Uptime', '10']],
    }),
    kill: vi.fn<MysqlClient['kill']>().mockResolvedValue(undefined),
    exportSql: vi.fn<MysqlClient['exportSql']>().mockResolvedValue(12),
    importSql: vi.fn<MysqlClient['importSql']>().mockResolvedValue(7),
    connect: vi.fn<MysqlClient['connect']>().mockResolvedValueOnce(connection).mockResolvedValueOnce(second),
    disconnect: vi.fn<MysqlClient['disconnect']>().mockResolvedValue(undefined),
    profiles: vi.fn<MysqlClient['profiles']>().mockResolvedValue([]),
    remember: vi.fn<MysqlClient['remember']>().mockResolvedValue([]),
    reconnect: vi.fn<MysqlClient['reconnect']>().mockResolvedValue(connection),
    forget: vi.fn<MysqlClient['forget']>().mockResolvedValue([]),
    catalog: vi.fn<MysqlClient['catalog']>().mockResolvedValue([{ name: 'qa', tables: [
      { name: 'users', kind: 'BASE TABLE', engine: 'InnoDB' },
      { name: 'reports', kind: 'VIEW', engine: null },
    ] }]),
    read: vi.fn<MysqlClient['read']>().mockResolvedValue(firstPage),
    describe: vi.fn<MysqlClient['describe']>().mockResolvedValue(structure),
    mutate: vi.fn<MysqlClient['mutate']>().mockResolvedValue(1),
    ddl: vi.fn<MysqlClient['ddl']>().mockResolvedValue(undefined),
    execute: vi.fn<MysqlClient['execute']>().mockResolvedValue(complete),
    cancel: vi.fn<MysqlClient['cancel']>().mockResolvedValue(undefined),
    exportCsv: vi.fn<MysqlClient['exportCsv']>().mockResolvedValue(1),
    importCsv: vi.fn<MysqlClient['importCsv']>().mockResolvedValue(1),
    backup: vi.fn<MysqlClient['backup']>().mockResolvedValue(120),
    restore: vi.fn<MysqlClient['restore']>().mockResolvedValue(120),
    transferStatus: vi.fn<MysqlClient['transferStatus']>().mockResolvedValue(null),
    cancelTransfer: vi.fn<MysqlClient['cancelTransfer']>().mockResolvedValue(undefined),
  } satisfies MysqlClient;
}

async function connect() {
  fireEvent.click(screen.getByRole('button', { name: 'Nueva conexión' }));
  const form = within(screen.getByRole('dialog', { name: 'Nueva conexión MySQL / MariaDB' }));
  fireEvent.change(form.getByLabelText('Usuario'), { target: { value: 'tester' } });
  fireEvent.change(form.getByLabelText('Contraseña'), { target: { value: 'fixture' } });
  fireEvent.click(form.getByRole('button', { name: 'Conectar' }));
  await screen.findByRole('button', { name: 'users' });
}

it('preserves the exact old row and requires confirmation for deleting it', async () => {
  const client = mockClient();
  render(<MysqlWorkspace query="" client={client} />);
  await connect();
  expect(client.connect).toHaveBeenCalledWith(expect.objectContaining({ host: '127.0.0.1', password: 'fixture' }));
  expect(client.remember).not.toHaveBeenCalled();
  fireEvent.click(screen.getByRole('button', { name: 'users' }));
  await screen.findByText('18446744073709551615');
  fireEvent.click(screen.getByRole('button', { name: 'Editar' }));
  const editor = within(screen.getByRole('dialog', { name: /Editar registro/ }));
  fireEvent.change(editor.getByLabelText('Modo de note'), { target: { value: 'value' } });
  fireEvent.change(editor.getByLabelText('Valor de note'), { target: { value: 'texto' } });
  fireEvent.click(editor.getByRole('button', { name: 'Guardar registro' }));
  await waitFor(() => expect(client.mutate).toHaveBeenCalledWith('mysql-1', { database: 'qa', name: 'users' }, {
    kind: 'update', values: { note: { kind: 'text', value: 'texto' } },
    original: { id: { kind: 'unsigned', value: '18446744073709551615' }, note: { kind: 'null' } },
  }));
  fireEvent.click(await screen.findByRole('button', { name: 'Eliminar' }));
  const deletion = within(screen.getByRole('dialog', { name: 'Confirmar operación' }));
  expect(deletion.getByRole('button', { name: 'Continuar' })).toBeDisabled();
  fireEvent.change(deletion.getByLabelText('Escribe qa.users'), { target: { value: 'qa.users' } });
  fireEvent.click(deletion.getByRole('button', { name: 'Continuar' }));
  await waitFor(() => expect(client.mutate).toHaveBeenLastCalledWith('mysql-1', { database: 'qa', name: 'users' },
    expect.objectContaining({ kind: 'delete', confirmation: 'qa.users' })));
});

it('keeps results and drafts on the originating server and cancels the exact operation', async () => {
  const client = mockClient();
  let resolve!: (output: MysqlQueryOutcome) => void;
  client.execute.mockReturnValueOnce(new Promise((done) => { resolve = done; }));
  render(<MysqlWorkspace query="" client={client} />);
  await connect();
  fireEvent.click(screen.getByRole('button', { name: 'SQL' }));
  fireEvent.change(screen.getByLabelText('Consulta SQL'), { target: { value: 'SELECT 1; SELECT 2;' } });
  fireEvent.click(screen.getByRole('button', { name: 'Ejecutar SQL' }));
  const request = client.execute.mock.calls[0][0];
  expect(request).toMatchObject({ connectionId: connection.id, database: 'qa', sql: 'SELECT 1; SELECT 2;' });
  fireEvent.click(screen.getByRole('button', { name: 'Cancelar consulta' }));
  expect(client.cancel).toHaveBeenCalledWith(connection.id, request.operationId);
  await connect();
  fireEvent.click(screen.getByRole('button', { name: 'SQL' }));
  expect(screen.getByLabelText('Consulta SQL', { selector: 'textarea[id="mysql-sql-mysql-2"]' })).toHaveValue('');
  await act(async () => resolve(complete));
  expect(screen.queryByRole('table')).not.toBeInTheDocument();
  fireEvent.click(screen.getByRole('button', { name: /Servidor QA/ }));
  expect(screen.getByLabelText('Consulta SQL', { selector: 'textarea[id="mysql-sql-mysql-1"]' })).toHaveValue('SELECT 1; SELECT 2;');
  expect(screen.getByRole('table')).toHaveTextContent('Consulta A completada');
});

it('sends restore only after confirming the new destination and refreshes the catalog', async () => {
  const client = mockClient();
  render(<MysqlWorkspace query="" client={client} />);
  await connect();
  fireEvent.click(screen.getByRole('button', { name: 'Restaurar respaldo' }));
  const dialog = within(screen.getByRole('dialog', { name: 'Restaurar respaldo' }));
  const restore = dialog.getByRole('button', { name: 'Seleccionar respaldo y restaurar' });
  fireEvent.change(dialog.getByLabelText('Nueva base de datos'), { target: { value: 'qa copy' } });
  fireEvent.change(dialog.getByLabelText('Confirma el nombre'), { target: { value: 'qa' } });
  expect(restore).toBeDisabled();
  fireEvent.change(dialog.getByLabelText('Confirma el nombre'), { target: { value: 'qa copy' } });
  fireEvent.click(restore);
  await screen.findByText('120 filas restauradas en qa copy.');
  expect(client.restore).toHaveBeenCalledWith('mysql-1', expect.any(String), 'qa copy', 'qa copy');
  await waitFor(() => expect(client.catalog).toHaveBeenCalledTimes(2));
});

it('shows native transfer progress and cancels only the active file operation', async () => {
  const client = mockClient();
  let finish!: (value: number | null) => void;
  client.backup.mockReturnValueOnce(new Promise((resolve) => { finish = resolve; }));
  client.transferStatus.mockImplementation(async (_session, operationId) => ({
    operationId, phase: 'backingUp', rows: '17', cancellable: true,
  }));
  render(<MysqlWorkspace query="" client={client} />);
  await connect();
  fireEvent.click(screen.getByRole('button', { name: 'Respaldar base' }));
  expect(await screen.findByText(/17 filas procesadas/)).toBeInTheDocument();
  const [session, operationId, database] = client.backup.mock.calls[0];
  expect(database).toBe('qa');
  fireEvent.click(screen.getByRole('button', { name: 'Cancelar transferencia' }));
  expect(client.cancelTransfer).toHaveBeenCalledWith(session, operationId);
  await act(async () => finish(null));
  expect(screen.queryByRole('button', { name: 'Cancelar transferencia' })).not.toBeInTheDocument();
});

it('exports a .sql dump and imports one only after typing the destination', async () => {
  const client = mockClient();
  render(<MysqlWorkspace query="" client={client} />);
  await connect();
  fireEvent.click(screen.getByRole('button', { name: 'Exportar .sql' }));
  await screen.findByText('Volcado .sql de qa guardado. 12 filas.');
  expect(client.exportSql).toHaveBeenCalledWith('mysql-1', expect.any(String), 'qa');
  fireEvent.click(screen.getByRole('button', { name: 'Importar .sql' }));
  const dialog = within(screen.getByRole('dialog', { name: 'Importar archivo .sql' }));
  const run = dialog.getByRole('button', { name: 'Seleccionar archivo e importar' });
  expect(run).toBeDisabled();
  fireEvent.change(dialog.getByLabelText('Confirmación de importación'), { target: { value: 'qa' } });
  fireEvent.click(run);
  await screen.findByText('7 sentencias ejecutadas en qa.');
  expect(client.importSql).toHaveBeenCalledWith('mysql-1', expect.any(String), 'qa', 'qa');
});

it('creates and grants accounts with typed confirmation and never offers to drop the current one', async () => {
  const client = mockClient();
  render(<MysqlWorkspace query="" client={client} />);
  await connect();
  fireEvent.click(screen.getByRole('button', { name: 'Usuarios y servidor' }));
  await screen.findByRole('button', { name: 'Eliminar usuario de app@localhost' });
  expect(screen.queryByRole('button', { name: 'Eliminar usuario de tester@localhost' })).toBeNull();
  fireEvent.click(screen.getByRole('button', { name: 'Conceder privilegios de app@localhost' }));
  const dialog = within(screen.getByRole('dialog', { name: 'Conceder privilegios' }));
  expect(dialog.getByRole('button', { name: 'Aplicar' })).toBeDisabled();
  fireEvent.change(dialog.getByLabelText('Confirmación de cuenta'), { target: { value: 'app@localhost' } });
  fireEvent.click(dialog.getByRole('button', { name: 'Aplicar' }));
  await waitFor(() => expect(client.userOperation).toHaveBeenCalledWith('mysql-1', { user: 'app', host: 'localhost' },
    { kind: 'grant', database: 'qa', privileges: ['select', 'showView'] }, 'app@localhost'));
  fireEvent.click(screen.getByRole('button', { name: 'Procesos y variables' }));
  fireEvent.click(await screen.findByRole('button', { name: 'Terminar proceso 42' }));
  const kill = within(screen.getByRole('dialog', { name: 'Terminar proceso' }));
  fireEvent.change(kill.getByLabelText('Confirmación de proceso'), { target: { value: '42' } });
  fireEvent.click(kill.getByRole('button', { name: 'Terminar proceso' }));
  await waitFor(() => expect(client.kill).toHaveBeenCalledWith('mysql-1', '42', '42'));
});
