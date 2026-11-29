import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { DomainWorkspace } from './DomainWorkspace';
import type { DomainsClient, DomainStatus } from './types';
import { domainsClient } from './client';
const item: DomainStatus = { config: { domain: 'app.localhost', projectPath: '/tmp/app', documentRoot: '/tmp/app/public', port: 8088, providerId: 'xampp-macos' }, state: 'stopped', url: 'http://app.localhost:8088/', resolution: 'browser_localhost', error: null };
function fixture(): DomainsClient {
  let domains: DomainStatus[] = [];
  return {
    providers: vi.fn(async () => [{ id: 'xampp-macos', label: 'XAMPP · Apache/PHP', apachePath: '/Applications/XAMPP/xamppfiles/bin/httpd', available: true, reason: null }]),
    list: vi.fn(async () => [...domains]),
    create: vi.fn(async input => { const created = { ...item, config: { ...input, documentRoot: `${input.projectPath}/public` } }; domains = [created]; return created; }),
    start: vi.fn(async () => { domains = domains.map(d => ({ ...d, state: 'php_ready' })); return domains[0]; }),
    stop: vi.fn(async () => { domains = domains.map(d => ({ ...d, state: 'stopped' })); return domains[0]; }),
    remove: vi.fn(async () => { domains = []; }),
    logs: vi.fn(async () => 'PHP check passed'),
    resolutionPlan: vi.fn(async domain => ({ domain, target: '/etc/hosts', diff: '+127.0.0.1 app.test', rollback: 'Eliminar únicamente la línea marcada', requiresPrivilege: true, applied: false, instructions: 'Propuesta pendiente; Kubo no aplica cambios privilegiados.' })),
    open:vi.fn().mockResolvedValue(undefined),
    pickProject: vi.fn(async () => '/tmp/app'),
  };
}
describe('domain workspace', () => {
  it('rejects browser calls without inventing domains', async () => {
    await expect(domainsClient.list()).rejects.toThrow('Abre Kubo como aplicación de escritorio');
  });
  it('creates, starts, stops and removes only the saved configuration', async () => {
    const client = fixture(); render(<DomainWorkspace client={client} />);
    await screen.findByText('No hay dominios guardados');
    fireEvent.click(screen.getByRole('button', { name: 'Nuevo dominio' }));
    fireEvent.change(screen.getByLabelText('Dominio'), { target: { value: 'app.localhost' } });
    fireEvent.click(screen.getByRole('button', { name: 'Elegir' }));
    await waitFor(() => expect(screen.getByPlaceholderText('/ruta/al/proyecto')).toHaveValue('/tmp/app'));
    fireEvent.click(screen.getByRole('button', { name: 'Guardar dominio' }));
    await screen.findByText('app.localhost');
    expect(client.create).toHaveBeenCalledWith({ domain: 'app.localhost', projectPath: '/tmp/app', port: 8088, providerId: 'xampp-macos' });
    fireEvent.click(screen.getByRole('button', { name: 'Iniciar' }));
    await screen.findByText('PHP listo');
    fireEvent.click(screen.getByRole('button',{name:'Abrir http://app.localhost:8088/'}));
    await waitFor(()=>expect(client.open).toHaveBeenCalledWith('app.localhost'));
    await waitFor(()=>expect(screen.getByRole('button',{name:'Detener'})).toBeEnabled());
    expect(screen.getByRole('button', { name: 'Eliminar configuración de app.localhost' })).toBeDisabled();
    fireEvent.click(screen.getByRole('button', { name: 'Detener' }));
    await screen.findByText('Detenido');
    fireEvent.click(screen.getByRole('button', { name: 'Eliminar configuración de app.localhost' }));
    expect(screen.getByText(/Los archivos del proyecto se conservan/)).toBeVisible();
    fireEvent.click(screen.getByRole('button', { name: 'Eliminar configuración' }));
    await screen.findByText('No hay dominios guardados');
    expect(client.remove).toHaveBeenCalledWith('app.localhost');
  });
  it('shows backend errors and keeps privileged changes as unapplied plans', async () => {
    const client = fixture(); vi.mocked(client.list).mockResolvedValue([{ ...item, state: 'error', error: 'Puerto ocupado' }]);
    render(<DomainWorkspace client={client} />);
    await screen.findByText('Puerto ocupado');
    fireEvent.click(screen.getByRole('button', { name: 'Resolución' }));
    await screen.findByText('Cambio propuesto · no aplicado');
    expect(screen.getByText(/Kubo no aplica cambios privilegiados/)).toBeVisible();
    expect(screen.queryByRole('button', { name: /Aplicar/ })).not.toBeInTheDocument();
  });
});
