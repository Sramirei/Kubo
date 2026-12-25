import { act, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { MongoWorkspace } from './MongoWorkspace';
import type { MongoClient, Page, TransferJob } from './client';

const json = '{"_id":{"$oid":"66930f4e0ef6072bda92dc03"},"z":{"$numberLong":"9007199254740993"},"date":{"$date":{"$numberLong":"-1"}}}';
const source = { database: 'laboratorio', collection: 'personas' };
const connection = { id: 'mongo-local', host: '127.0.0.1', port: 27017, username: null, authDatabase: 'admin' };
const page: Page = { documents: [{ json, editable: true, oversized: false }], nextOffset: null, elapsedMs: 2 };
const transfer: TransferJob = { id: 'job-1', kind: 'restore', phase: 'running', target: { database: 'copia', collection: '' }, documents: 0, bytes: 0, error: null };
const fixture = (): MongoClient => ({
  connect: vi.fn().mockResolvedValue(connection),
  disconnect: vi.fn().mockResolvedValue(undefined),
  profiles: vi.fn().mockResolvedValue([]),
  remember: vi.fn().mockResolvedValue([{ ...connection, id: 'profile-1' }]),
  forget: vi.fn().mockResolvedValue([]),
  reconnect: vi.fn().mockResolvedValue(connection),
  catalog: vi.fn().mockImplementation((_id: string, database?: string) => Promise.resolve(database
    ? { databases: [], collections: [
      { name: 'personas', kind: 'collection', writable: true },
      { name: 'pedidos', kind: 'view', writable: false },
    ] }
    : { databases: ['laboratorio'], collections: [] })),
  describe: vi.fn().mockResolvedValue({ writable: true, validator: '{}', options: '{}', validationLevel: 'strict', validationAction: 'error',
    indexes: [{ name: '_id_', keys: '{"_id":{"$numberInt":"1"}}', options: '{}' }] }),
  find: vi.fn().mockResolvedValue(page),
  aggregate: vi.fn().mockResolvedValue({ documents: [], nextOffset: null, elapsedMs: 3 }),
  mutate: vi.fn().mockResolvedValue({ affected: 1, idJson: '{"_id":{"$oid":"66930f4e0ef6072bda92dc03"}}' }),
  admin: vi.fn().mockResolvedValue(undefined),
  cancel: vi.fn().mockResolvedValue(undefined),
  startTransfer: vi.fn().mockResolvedValue(transfer),
  transferStatus: vi.fn().mockResolvedValue({ ...transfer, phase: 'complete', documents: 1, bytes: 122 }),
});

async function open(api: MongoClient) {
  render(<MongoWorkspace query="" client={api}/>);
  fireEvent.click(screen.getByRole('button', { name: 'Nueva conexión MongoDB' }));
  fireEvent.click(within(await screen.findByRole('dialog')).getByRole('button', { name: 'Conectar' }));
  fireEvent.click(await screen.findByRole('button', { name: 'laboratorio' }));
  fireEvent.click(await screen.findByRole('button', { name: 'personas' }));
}
async function read() {
  fireEvent.click(screen.getByRole('button', { name: 'Consultar documentos' }));
  await screen.findByText(json);
}

describe('MongoDB workspace', () => {
  it('loads the actual catalog through the injected client after explicit connection', async () => {
    const api = fixture();
    await open(api);
    expect(api.connect).toHaveBeenCalledWith({ host: '127.0.0.1', port: 27017, username: null, password: null, authDatabase: 'admin' });
    expect(api.catalog).toHaveBeenCalledWith(connection.id, source.database);
    expect(api.find).not.toHaveBeenCalled();
    expect(screen.queryByRole('tab', { name: 'SQL' })).not.toBeInTheDocument();
    await read();
    expect(api.find).toHaveBeenCalledWith(expect.objectContaining({ target: source, offset: 0, filter: '{}', projection: '{}', sort: '{}' }));
  });

  it('distinguishes a failed catalog read from an empty server', async () => {
    const api = fixture();
    vi.mocked(api.catalog).mockRejectedValueOnce('Permiso denegado.');
    render(<MongoWorkspace query="" client={api}/>);
    fireEvent.click(screen.getByRole('button', { name: 'Nueva conexión MongoDB' }));
    fireEvent.click(within(await screen.findByRole('dialog')).getByRole('button', { name: 'Conectar' }));
    expect(await screen.findByText('No se pudieron leer las bases')).toBeVisible();
    expect(screen.queryByText('No hay bases visibles')).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: 'Actualizar catálogo' }));
    const database = await screen.findByRole('button', { name: 'laboratorio' });
    vi.mocked(api.catalog).mockRejectedValueOnce('Permiso denegado.');
    fireEvent.click(database);
    expect(await screen.findByText('No se pudieron leer las colecciones')).toBeVisible();
    expect(screen.queryByText('No hay colecciones visibles')).not.toBeInTheDocument();
  });

  it('retains canonical text for a conditional replacement and shows actual error', async () => {
    const api = fixture();
    vi.mocked(api.mutate).mockRejectedValue('El documento cambió. Vuelve a consultarlo.');
    await open(api);
    await read();
    fireEvent.click(screen.getByRole('button', { name: 'Editar documento 1' }));
    const dialog = await screen.findByRole('dialog');
    const text = within(dialog).getByLabelText('Documento Extended JSON');
    expect(text).toHaveValue(json);
    const next = json.replace('9007199254740993', '9007199254740997');
    fireEvent.change(text, { target: { value: next } });
    expect(api.mutate).not.toHaveBeenCalled();
    fireEvent.click(within(dialog).getByRole('button', { name: 'Guardar documento' }));
    expect(await within(dialog).findByRole('alert')).toHaveTextContent('El documento cambió');
    expect(text).toHaveValue(next);
    expect(api.mutate).toHaveBeenCalledWith(expect.objectContaining({ id: connection.id, action: 'replace', original: json, document: next, target: source }));
  });

  it('cancels only the selected operation when the collection changes', async () => {
    const api = fixture();
    let answer: (value: Page) => void = () => undefined;
    vi.mocked(api.find).mockImplementationOnce(() => new Promise(resolve => { answer = resolve; }));
    await open(api);
    fireEvent.click(screen.getByRole('button', { name: 'Consultar documentos' }));
    const first = vi.mocked(api.find).mock.calls[0][0];
    fireEvent.click(screen.getByRole('button', { name: 'pedidos Vista' }));
    await waitFor(() => expect(api.cancel).toHaveBeenCalledWith(connection.id, first.operationId));
    await act(async () => answer(page));
    expect(screen.queryByText(json)).not.toBeInTheDocument();
    expect(screen.getByText('Solo inspección')).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Nuevo documento' })).not.toBeInTheDocument();
  });

  it('preserves the aggregation draft on return to its collection', async () => {
    const api = fixture();
    await open(api);
    fireEvent.click(screen.getByRole('tab', { name: 'Agregación' }));
    const text = '[{"$match":{"activo":true}}]';
    fireEvent.change(screen.getByLabelText('Pipeline de agregación'), { target: { value: text } });
    fireEvent.click(screen.getByRole('button', { name: 'pedidos Vista' }));
    fireEvent.click(screen.getByRole('button', { name: 'personas' }));
    fireEvent.click(screen.getByRole('tab', { name: 'Agregación' }));
    expect(screen.getByLabelText('Pipeline de agregación')).toHaveValue(text);
    fireEvent.click(screen.getByRole('button', { name: 'Ejecutar agregación' }));
    await screen.findByText('La consulta no devolvió documentos.');
    expect(api.aggregate).toHaveBeenCalledWith(expect.objectContaining({ pipeline: text, target: source }));
  });

  it('asks for the exact namespace before a delete reaches MongoDB', async () => {
    const api = fixture();
    await open(api);
    await read();
    fireEvent.click(screen.getByRole('button', { name: 'Eliminar documento 1' }));
    const dialog = await screen.findByRole('dialog');
    const proceed = within(dialog).getByRole('button', { name: 'Continuar' });
    expect(proceed).toBeDisabled();
    fireEvent.change(within(dialog).getByLabelText('Escribe laboratorio.personas'), { target: { value: 'laboratorio.personas' } });
    fireEvent.click(proceed);
    await screen.findByText('Documento eliminado.');
    expect(api.mutate).toHaveBeenCalledWith(expect.objectContaining({ action: 'delete', original: json, confirmation: 'laboratorio.personas' }));
  });

  it('confirms a new database name before launching a native restore and reports progress', async () => {
    const api = fixture();
    await open(api);
    fireEvent.click(screen.getByText('Importación y respaldos'));
    fireEvent.click(screen.getByRole('button', { name: 'Restaurar base' }));
    const dialog = await screen.findByRole('dialog');
    fireEvent.change(within(dialog).getByLabelText('Base nueva'), { target: { value: 'copia' } });
    const choose = within(dialog).getByRole('button', { name: 'Seleccionar archivo' });
    expect(choose).toBeDisabled();
    fireEvent.change(within(dialog).getByLabelText('Escribe copia para confirmar'), { target: { value: 'copia' } });
    fireEvent.click(choose);
    await screen.findByText(/Completada.*1 documentos.*122 bytes/);
    expect(api.startTransfer).toHaveBeenCalledWith({ id: connection.id, kind: 'restore', scope: 'database', target: { database: 'copia', collection: '' }, confirmation: 'copia' });
    expect(api.transferStatus).toHaveBeenCalledWith(connection.id, transfer.id);
  });
});

describe('MongoDB profile boundary', () => {
  it('shows an error instead of crashing when the initial profile response is null', async () => {
    const api = fixture();
    vi.mocked(api.profiles).mockResolvedValue(null as unknown as Awaited<ReturnType<MongoClient['profiles']>>);
    render(<MongoWorkspace query="" client={api}/>);
    expect(await screen.findByRole('alert')).toHaveTextContent('lista de perfiles');
    expect(screen.getByRole('button', { name: 'Nueva conexión MongoDB' })).toBeInTheDocument();
  });

  it('keeps the session open and reports an invalid remember response without optimistic success', async () => {
    const api = fixture();
    vi.mocked(api.remember).mockResolvedValue(null as unknown as Awaited<ReturnType<MongoClient['remember']>>);
    await open(api);
    fireEvent.click(screen.getByRole('button', { name: 'Guardar perfil' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('lista de perfiles');
    expect(screen.getByRole('button', { name: 'personas' })).toBeInTheDocument();
    expect(screen.queryByText('Perfil MongoDB guardado.')).not.toBeInTheDocument();
  });

  it('preserves the previous profile list when forget returns null', async () => {
    const api = fixture();
    vi.mocked(api.profiles).mockResolvedValue([{ ...connection, id: 'profile-1' }]);
    vi.mocked(api.forget).mockResolvedValue(null as unknown as Awaited<ReturnType<MongoClient['forget']>>);
    render(<MongoWorkspace query="" client={api}/>);
    fireEvent.click(await screen.findByText('Perfiles MongoDB guardados'));
    fireEvent.click(screen.getByRole('button', { name: 'Eliminar perfil' }));
    fireEvent.click(within(await screen.findByRole('dialog')).getByRole('button', { name: 'Continuar' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('lista de perfiles');
    expect(screen.getByRole('button', { name: 'Conectar perfil' })).toBeInTheDocument();
  });
});
