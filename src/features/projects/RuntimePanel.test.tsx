import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { RuntimePanel } from './RuntimePanel';
import type { RuntimeClient, RuntimePlan, RuntimeStatus } from './runtime';

const input = { script: 'dev', providerId: 'node-1', port: 5173, proxy: null };
const plan: RuntimePlan = { projectId: 'project-1', input, revision: 'review-1', argv: ['/node', '/npm-cli.js', 'run', 'dev', '--', '--port', '5173'], node: '/node', npm: '/npm-cli.js', reviewedFiles: ['package.json', 'package-lock.json', 'vite.config.ts'] };
const stopped: RuntimeStatus = { projectId: 'project-1', state: 'stopped', url: null, error: null, recipe: null };
function fixture(): RuntimeClient {
  let current = stopped;
  return {
    inspect: vi.fn(async () => ({ projectId: 'project-1', scripts: [{ name: 'dev', command: 'vite', supported: true, reason: null }, { name: 'build', command: 'vite build', supported: false, reason: 'Solo servidores Vite directos.' }], providers: [{ id: 'node-1', node: '/node', npm: '/npm-cli.js', nodeVersion: '22.23.2', npmVersion: '10.9.8' }], reason: null })),
    preview: vi.fn(async () => plan),
    start: vi.fn(async () => { current = { ...stopped, state: 'ready', url: 'http://127.0.0.1:5173/', recipe: plan }; return current; }),
    status: vi.fn(async () => current),
    stop: vi.fn(async () => { current = { ...stopped, recipe: plan }; return current; }),
    logs: vi.fn(async () => 'Servidor de prueba listo'),
    open: vi.fn(async () => undefined),
    release: vi.fn(async () => { current = { ...stopped, recipe: plan }; return current; }),
  };
}
describe('project runtime panel', () => {
  it('requires a new provider selection when the saved provider is no longer available', async () => {
    const client = fixture();
    vi.mocked(client.status).mockResolvedValue({ ...stopped, recipe: { ...plan, input: { ...input, providerId: 'obsolete-provider' } } });
    render(<RuntimePanel id="project-1" name="Tienda" client={client} close={() => undefined} />);
    const provider = await screen.findByLabelText('Proveedor Node/npm');
    await waitFor(() => expect(provider).toHaveValue(''));
    expect(screen.getByRole('button', { name: 'Revisar arranque' })).toBeDisabled();
    fireEvent.change(provider, { target: { value: 'node-1' } });
    expect(screen.getByRole('button', { name: 'Revisar arranque' })).toBeEnabled();
  });
  it('reviews the exact recipe and requires consent before starting', async () => {
    const client = fixture();
    render(<RuntimePanel id="project-1" name="Tienda" client={client} close={() => undefined} />);
    await screen.findByRole('button', { name: 'Revisar arranque' });
    expect(client.start).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole('button', { name: 'Revisar arranque' }));
    await screen.findByText('vite.config.ts');
    expect(screen.getByText('/node /npm-cli.js run dev -- --port 5173')).toBeVisible();
    const start = screen.getByRole('button', { name: 'Iniciar proyecto' });
    expect(start).toBeDisabled();
    fireEvent.click(screen.getByLabelText('Permitir ejecutar el código de este proyecto con mis permisos'));
    fireEvent.click(start);
    await screen.findByText('http://127.0.0.1:5173/');
    expect(client.start).toHaveBeenCalledWith('project-1', input, 'review-1', true);
    fireEvent.click(screen.getByRole('button', { name: 'Abrir proyecto' }));
    await waitFor(() => expect(client.open).toHaveBeenCalledWith('project-1'));
    fireEvent.click(screen.getByRole('button', { name: 'Ver logs' }));
    await screen.findByText('Servidor de prueba listo');
    fireEvent.click(screen.getByRole('button', { name: 'Detener proyecto' }));
    await waitFor(() => expect(client.stop).toHaveBeenCalledWith('project-1'));
  });
  it('invalidates the review when the port changes and shows backend rejection', async () => {
    const client = fixture();
    render(<RuntimePanel id="project-1" name="Tienda" client={client} close={() => undefined} />);
    fireEvent.click(await screen.findByRole('button', { name: 'Revisar arranque' }));
    await screen.findByText('vite.config.ts');
    fireEvent.change(screen.getByLabelText('Puerto del proyecto'), { target: { value: '5180' } });
    expect(screen.queryByRole('button', { name: 'Iniciar proyecto' })).not.toBeInTheDocument();
    vi.mocked(client.preview).mockRejectedValue(new Error('El manifiesto cambió; revisa de nuevo.'));
    fireEvent.click(screen.getByRole('button', { name: 'Revisar arranque' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('El manifiesto cambió');
    expect(client.start).not.toHaveBeenCalled();
  });
  it('explains unavailable providers without offering an executable recipe', async () => {
    const client = fixture();
    vi.mocked(client.inspect).mockResolvedValue({ projectId: 'project-1', scripts: [], providers: [], reason: 'Instala las dependencias del proyecto antes de iniciar.' });
    render(<RuntimePanel id="project-1" name="Tienda" client={client} close={() => undefined} />);
    await screen.findByText('Instala las dependencias del proyecto antes de iniciar.');
    expect(screen.queryByRole('button', { name: 'Revisar arranque' })).not.toBeInTheDocument();
  });
  it('keeps stop available if inspection fails for an already running project', async () => {
    const client = fixture();
    vi.mocked(client.inspect).mockRejectedValue(new Error('No se pudo revisar el manifiesto.'));
    vi.mocked(client.status).mockResolvedValue({ ...stopped, state: 'ready', recipe: plan, url: 'http://127.0.0.1:5173/' });
    render(<RuntimePanel id="project-1" name="Tienda" client={client} close={() => undefined} />);
    expect(await screen.findByRole('button', { name: 'Detener proyecto' })).toBeEnabled();
    expect(await screen.findByRole('alert')).toHaveTextContent('No se pudo revisar el manifiesto.');
  });
  it('releases an unconfirmed environment only after the user confirms the check', async () => {
    const client = fixture();
    vi.mocked(client.status).mockResolvedValue({ ...stopped, state: 'uncertain', recipe: plan, error: 'No se ha confirmado la salida del grupo anterior.' });
    render(<RuntimePanel id="project-1" name="Tienda" client={client} close={() => undefined} />);
    const release = await screen.findByRole('button', { name: 'Liberar entorno' });
    expect(release).toBeDisabled();
    fireEvent.click(screen.getByLabelText('He comprobado que no queda ningún proceso de este proyecto en marcha'));
    fireEvent.click(release);
    await waitFor(() => expect(client.release).toHaveBeenCalledWith('project-1', true));
    await screen.findByText('Detenido');
  });
  it('authorizes a Kubo domain as part of the reviewed recipe', async () => {
    const client = fixture();
    render(<RuntimePanel id="project-1" name="Tienda" client={client} close={() => undefined} />);
    fireEvent.click(await screen.findByLabelText('Publicar con un dominio de Kubo'));
    const review = screen.getByRole('button', { name: 'Revisar arranque' });
    expect(review).toBeDisabled();
    fireEvent.change(screen.getByLabelText('Dominio autorizado'), { target: { value: 'Tienda.localhost' } });
    fireEvent.change(screen.getByLabelText('Puerto del dominio'), { target: { value: '5173' } });
    expect(review).toBeDisabled();
    expect(screen.getByText('El puerto del dominio debe ser distinto al del proyecto.')).toBeVisible();
    fireEvent.change(screen.getByLabelText('Puerto del dominio'), { target: { value: '8100' } });
    const withProxy = { ...input, proxy: { domain: 'tienda.localhost', port: 8100 } };
    vi.mocked(client.preview).mockResolvedValue({ ...plan, input: withProxy });
    fireEvent.click(review);
    expect(await screen.findByText('tienda.localhost:8100')).toBeVisible();
    expect(client.preview).toHaveBeenCalledWith('project-1', withProxy);
    fireEvent.click(screen.getByLabelText('Publicar con un dominio de Kubo'));
    expect(screen.queryByRole('button', { name: 'Iniciar proyecto' })).not.toBeInTheDocument();
  });
});
