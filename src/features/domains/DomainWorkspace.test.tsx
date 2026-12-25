import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { DomainWorkspace } from './DomainWorkspace';
import type { DomainsClient, DomainStatus } from './types';
import { domainsClient } from './client';
import type { RuntimeStatus } from '../projects/runtime';
const item: DomainStatus = { config: { domain: 'app.localhost', projectPath: '/tmp/app', documentRoot: '/tmp/app/public', port: 8088, providerId: 'xampp-macos' }, state: 'stopped', url: 'http://app.localhost:8088/', resolution: 'browser_localhost', error: null };
function fixture(): DomainsClient {
  let domains: DomainStatus[] = [];
  return {
    phpSettings: vi.fn(async () => null),
    savePhpSettings: vi.fn(async () => undefined),
    detect: vi.fn(async () => ({ domains: [], scanned: [], warnings: [] })),
    update: vi.fn(async (_domain, input) => { domains = domains.map(d => ({ ...d, config: { ...d.config, ...input } })); return domains[0]; }),
    providers: vi.fn(async () => [{ id: 'xampp-macos', label: 'XAMPP · Apache/PHP', apachePath: '/Applications/XAMPP/xamppfiles/bin/httpd', available: true, reason: null }]),
    list: vi.fn(async () => [...domains]),
    create: vi.fn(async input => { const created = { ...item, config: { ...input, documentRoot: `${input.projectPath}/public` } }; domains = [created]; return created; }),
    start: vi.fn(async () => { domains = domains.map(d => ({ ...d, state: 'php_ready' })); return domains[0]; }),
    stop: vi.fn(async () => { domains = domains.map(d => ({ ...d, state: 'stopped' })); return domains[0]; }),
    remove: vi.fn(async () => { domains = []; }),
    logs: vi.fn(async () => 'PHP check passed'),
    resolutionPlan: vi.fn(async domain => ({ domain, target: '/etc/hosts', diff: '+127.0.0.1 app.test', rollback: 'Eliminar únicamente la línea marcada', requiresPrivilege: true, applied: false, instructions: 'Revisa la línea propuesta.', action: 'add' as const, revision: 'abc' })),
    applyResolution: vi.fn(async domain => ({ domain, target: '/etc/hosts', diff: '-127.0.0.1 app.test', rollback: 'Eliminar únicamente la línea marcada', requiresPrivilege: true, applied: true, instructions: 'Línea aplicada.', action: 'remove' as const, revision: 'def' })),
    open:vi.fn().mockResolvedValue(undefined),
    pickProject: vi.fn(async () => '/tmp/app'),
  };
}
describe('domain workspace', () => {
  it('announces the same desktop-only failure once when both domain loads fail', async () => {
    const client = fixture();
    const failure = new Error('Abre Kubo como aplicación de escritorio para gestionar dominios locales.');
    vi.mocked(client.list).mockRejectedValue(failure);
    vi.mocked(client.detect).mockRejectedValue(failure);
    render(<DomainWorkspace client={client} />);
    await screen.findByText('No se pudo completar la detección.');
    expect(screen.getAllByRole('alert')).toHaveLength(1);
  });
  it('detects existing sites even when managed domains cannot load', async () => {
    const client = fixture();
    vi.mocked(client.list).mockRejectedValue(new Error('Dominios gestionados no disponibles.'));
    vi.mocked(client.detect).mockResolvedValue({ warnings: [], scanned: ['/etc/hosts'], domains: [
      { domain: 'existente.test', sources: ['hosts'], originFiles: ['/etc/hosts'], documentRoot: null, port: null, address: '127.0.0.1', managed: false, kuboHostsLine: false, importable: true, importName: 'existente.test', note: null },
    ] });
    render(<DomainWorkspace client={client} />);
    expect(await screen.findByText('existente.test')).toBeVisible();
    expect(screen.getByText('Dominios gestionados no disponibles.')).toBeVisible();
    vi.mocked(client.detect).mockResolvedValue({ domains: [], scanned: [], warnings: [] });
    fireEvent.click(screen.getByRole('button', { name: 'Buscar de nuevo' }));
    await screen.findByText('No se detectaron otros dominios locales fuera de Kubo.');
    expect(screen.queryByText('existente.test')).not.toBeInTheDocument();
  });
  it('does not present a failed read as an empty list and recovers with Actualizar', async () => {
    const client = fixture();
    vi.mocked(client.list).mockRejectedValueOnce(new Error('Configuración dañada.')).mockResolvedValue([item]);
    render(<DomainWorkspace client={client} />);
    expect(await screen.findByText('Configuración dañada.')).toBeVisible();
    expect(screen.queryByText('No hay dominios guardados')).not.toBeInTheDocument();
    expect(screen.queryByText(/No se encontró Apache compatible/)).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: 'Actualizar' }));
    expect(await screen.findByText('app.localhost')).toBeVisible();
    expect(screen.queryByText('Configuración dañada.')).not.toBeInTheDocument();
  });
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
  it('applies a .test line only after the reviewed plan is accepted', async () => {
    const client = fixture(); vi.mocked(client.list).mockResolvedValue([{ ...item, config: { ...item.config, domain: 'app.test' }, resolution: 'hosts_entry_required' }]);
    render(<DomainWorkspace client={client} />);
    fireEvent.click(await screen.findByRole('button', { name: 'Resolución' }));
    await screen.findByText('Cambio propuesto · no aplicado');
    expect(client.applyResolution).not.toHaveBeenCalled();
    const apply = await screen.findByRole('button', { name: 'Aplicar resolución' });
    await waitFor(() => expect(apply).toBeEnabled());
    fireEvent.click(apply);
    await screen.findByRole('button', { name: 'Quitar resolución' });
    expect(client.applyResolution).toHaveBeenCalledWith('app.test', 'add', 'abc');
  });
  it('suggests a port that no saved domain uses', async () => {
    const client = fixture(); vi.mocked(client.list).mockResolvedValue([item]);
    render(<DomainWorkspace client={client} />);
    await screen.findByText('app.localhost');
    fireEvent.click(screen.getByRole('button', { name: 'Nuevo dominio' }));
    expect(screen.getByLabelText('Puerto')).toHaveValue(8089);
  });
  it('shows backend errors and keeps privileged changes as unapplied plans', async () => {
    const client = fixture(); vi.mocked(client.list).mockResolvedValue([{ ...item, state: 'error', error: 'Puerto ocupado' }]);
    render(<DomainWorkspace client={client} />);
    await screen.findByText('Puerto ocupado');
    fireEvent.click(screen.getByRole('button', { name: 'Resolución' }));
    await screen.findByText('Cambio propuesto · no aplicado');
    // El contenido se monta antes del efecto que abre el diálogo nativo.
    await waitFor(() => expect(screen.getByText('Revisa la línea propuesta.')).toBeVisible());
    expect(client.applyResolution).not.toHaveBeenCalled();
  });
  it('saves typed PHP limits only while the domain is stopped', async () => {
    const client = fixture(); vi.mocked(client.list).mockResolvedValue([item]);
    render(<DomainWorkspace client={client} />);
    fireEvent.click(await screen.findByRole('button', { name: 'PHP' }));
    fireEvent.change(await screen.findByLabelText('Memoria (MB)'), { target: { value: '512' } });
    fireEvent.click(screen.getByRole('button', { name: 'Guardar valores PHP' }));
    await waitFor(() => expect(client.savePhpSettings).toHaveBeenCalledWith('app.localhost', expect.objectContaining({ memoryLimitMb: 512 })));
  });
  it('lists detected domains, explains their origin and imports one into the creation form', async () => {
    const client = fixture();
    const base = { originFiles: ['/etc/hosts'], address: null, kuboHostsLine: false, note: null };
    vi.mocked(client.detect).mockResolvedValue({ warnings: [], scanned: ['/etc/hosts'], domains: [
      { ...base, domain: 'tienda.test', sources: ['hosts', 'apache'], originFiles: ['/etc/hosts', '/etc/apache2/sites-enabled/tienda.conf'], documentRoot: '/Users/dev/tienda/public', port: 8080, address: '127.0.0.1', managed: false, importable: true, importName: 'tienda.test' },
      { ...base, domain: 'viejo.local', sources: ['hosts'], documentRoot: null, port: null, managed: false, importable: false, importName: '', note: 'El nombre no se puede convertir.' },
      { ...base, domain: 'app.localhost', sources: ['nginx'], documentRoot: '/tmp/app', port: 8088, managed: true, importable: false, importName: 'app.localhost' },
    ] });
    render(<DomainWorkspace client={client} />);
    await screen.findByText('tienda.test');
    expect(screen.queryByText('app.localhost')).not.toBeInTheDocument();
    expect(screen.getByText(/ya están gestionados por Kubo/)).toBeVisible();
    expect(screen.getByRole('button', { name: 'Importar viejo.local a Kubo' })).toBeDisabled();
    fireEvent.click(screen.getByRole('button', { name: 'Ver origen de tienda.test' }));
    await screen.findByText('/etc/apache2/sites-enabled/tienda.conf');
    fireEvent.click(screen.getByRole('button', { name: 'Cerrar' }));
    fireEvent.click(screen.getByRole('button', { name: 'Importar tienda.test a Kubo' }));
    expect(await screen.findByLabelText('Dominio')).toHaveValue('tienda.test');
    expect(screen.getByPlaceholderText('/ruta/al/proyecto')).toHaveValue('/Users/dev/tienda/public');
    fireEvent.click(screen.getByRole('button', { name: 'Guardar dominio' }));
    await waitFor(() => expect(client.create).toHaveBeenCalledWith({ domain: 'tienda.test', projectPath: '/Users/dev/tienda/public', port: 8088, providerId: 'xampp-macos' }));
  });
  it('edits a stopped domain and blocks editing while it runs', async () => {
    const client = fixture(); vi.mocked(client.list).mockResolvedValue([item]);
    const { unmount } = render(<DomainWorkspace client={client} />);
    fireEvent.click(await screen.findByRole('button', { name: 'Editar app.localhost' }));
    fireEvent.change(await screen.findByLabelText('Puerto'), { target: { value: '8099' } });
    fireEvent.click(screen.getByRole('button', { name: 'Guardar cambios' }));
    await waitFor(() => expect(client.update).toHaveBeenCalledWith('app.localhost', { domain: 'app.localhost', projectPath: '/tmp/app', port: 8099, providerId: 'xampp-macos' }));
    unmount();
    vi.mocked(client.list).mockResolvedValue([{ ...item, state: 'php_ready' }]);
    render(<DomainWorkspace client={client} />);
    expect(await screen.findByRole('button', { name: 'Editar app.localhost' })).toBeDisabled();
  });
  const vite = { id: 'p1', name: 'Tienda', path: '/tmp/tienda', technology: 'Node', startCommand: '', notes: '', technologies: ['Node'], available: true };
  const idle = { projectId: 'p1', state: 'stopped' as const, url: null, error: null, recipe: null };
  const recipe = (domain: string, port: number) => ({ projectId: 'p1', input: { script: 'dev', providerId: 'node-1', port: 5173, proxy: { domain, port } }, revision: 'r', argv: [], node: '/node', npm: '/npm', reviewedFiles: [] });
  function open(client: DomainsClient, status = vi.fn(async () => idle as RuntimeStatus)) {
    render(<DomainWorkspace client={client} projects={{ list: vi.fn(async () => [vite]) }} runtime={{ status }} />);
  }
  async function newDomain(name: string) {
    fireEvent.click(await screen.findByRole('button', { name: 'Nuevo dominio' }));
    fireEvent.change(screen.getByLabelText('Dominio'), { target: { value: name } });
  }
  it('creates a static site from a compiled folder with the SPA fallback', async () => {
    const client = fixture(); open(client);
    await newDomain('web.localhost');
    expect(screen.getByLabelText('Tipo de sitio')).toHaveValue('php');
    fireEvent.change(screen.getByLabelText('Tipo de sitio'), { target: { value: 'static' } });
    fireEvent.change(screen.getByLabelText('Carpeta compilada'), { target: { value: '/tmp/web/dist' } });
    fireEvent.click(screen.getByLabelText('Es una SPA: servir index.html en rutas desconocidas'));
    fireEvent.click(screen.getByRole('button', { name: 'Guardar dominio' }));
    await waitFor(() => expect(client.create).toHaveBeenCalledWith({ domain: 'web.localhost', projectPath: '/tmp/web/dist', port: 8088, providerId: 'xampp-macos', target: { kind: 'static', spa: true } }));
  });
  it('creates a proxy from a registered project and explains the missing recipe', async () => {
    const client = fixture(); open(client);
    await newDomain('tienda.localhost');
    fireEvent.change(screen.getByLabelText('Tipo de sitio'), { target: { value: 'proxy' } });
    expect(screen.queryByPlaceholderText('/ruta/al/proyecto')).not.toBeInTheDocument();
    fireEvent.change(await screen.findByLabelText('Proyecto registrado'), { target: { value: 'p1' } });
    expect(await screen.findByText(/activa «Publicar con un dominio de Kubo» con tienda\.localhost y el puerto 8088/)).toBeVisible();
    fireEvent.click(screen.getByRole('button', { name: 'Guardar dominio' }));
    await waitFor(() => expect(client.create).toHaveBeenCalledWith({ domain: 'tienda.localhost', projectPath: '/tmp/tienda', port: 8088, providerId: 'xampp-macos', target: { kind: 'proxy', projectId: 'p1' } }));
  });
  it('takes the domain and port that the running recipe authorizes', async () => {
    const client = fixture();
    open(client, vi.fn(async () => ({ ...idle, state: 'ready' as const, recipe: recipe('tienda.test', 8100) })));
    fireEvent.click(await screen.findByRole('button', { name: 'Nuevo dominio' }));
    fireEvent.change(screen.getByLabelText('Tipo de sitio'), { target: { value: 'proxy' } });
    fireEvent.change(await screen.findByLabelText('Proyecto registrado'), { target: { value: 'p1' } });
    await screen.findByText('El proyecto está disponible y autoriza este dominio.');
    expect(screen.getByLabelText('Dominio')).toHaveValue('tienda.test');
    expect(screen.getByLabelText('Puerto')).toHaveValue(8100);
    fireEvent.change(screen.getByLabelText('Puerto'), { target: { value: '8101' } });
    expect(screen.getByText(/su receta no autoriza tienda\.test:8101/)).toBeVisible();
  });
  it('keeps the dialog open and shows the native rejection', async () => {
    const client = fixture(); vi.mocked(client.create).mockRejectedValue(new Error('La carpeta compilada necesita un index.html.'));
    open(client);
    await newDomain('web.localhost');
    fireEvent.change(screen.getByLabelText('Tipo de sitio'), { target: { value: 'static' } });
    fireEvent.change(screen.getByLabelText('Carpeta compilada'), { target: { value: '/tmp/vacia' } });
    fireEvent.click(screen.getByRole('button', { name: 'Guardar dominio' }));
    expect((await screen.findAllByText('La carpeta compilada necesita un index.html.')).length).toBeGreaterThan(0);
    expect(screen.getByRole('dialog')).toBeVisible();
    expect(screen.queryByRole('heading', { name: 'web.localhost' })).not.toBeInTheDocument();
  });
  it('renders running static and proxy sites without PHP actions', async () => {
    const client = fixture();
    vi.mocked(client.list).mockResolvedValue([
      { ...item, state: 'ready', config: { ...item.config, domain: 'web.localhost', target: { kind: 'static', spa: true } }, url: 'http://web.localhost:8088/' },
      { ...item, state: 'ready', config: { ...item.config, domain: 'tienda.localhost', port: 8089, target: { kind: 'proxy', projectId: 'p1' } }, url: 'http://tienda.localhost:8089/' },
    ]);
    open(client);
    expect(await screen.findByText('Estático listo')).toBeVisible();
    expect(screen.getByText('Proxy listo')).toBeVisible();
    expect(screen.getByText('SPA')).toBeVisible();
    expect(screen.queryByRole('button', { name: 'PHP' })).not.toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Abrir http://web.localhost:8088/' })).toBeEnabled();
    expect(screen.getAllByRole('button', { name: 'Detener' })).toHaveLength(2);
    expect(screen.getByRole('button', { name: 'Editar web.localhost' })).toBeDisabled();
  });
  it('keeps the site type when editing', async () => {
    const client = fixture();
    vi.mocked(client.list).mockResolvedValue([{ ...item, config: { ...item.config, projectPath: '/tmp/web/dist', documentRoot: '/tmp/web/dist', target: { kind: 'static', spa: true } } }]);
    open(client);
    fireEvent.click(await screen.findByRole('button', { name: 'Editar app.localhost' }));
    expect(screen.getByLabelText('Tipo de sitio')).toHaveValue('static');
    fireEvent.change(screen.getByLabelText('Puerto'), { target: { value: '8099' } });
    fireEvent.click(screen.getByRole('button', { name: 'Guardar cambios' }));
    await waitFor(() => expect(client.update).toHaveBeenCalledWith('app.localhost', { domain: 'app.localhost', projectPath: '/tmp/web/dist', port: 8099, providerId: 'xampp-macos', target: { kind: 'static', spa: true } }));
  });
  it('offers static and proxy sites when Apache has no PHP', async () => {
    const client = fixture();
    vi.mocked(client.providers).mockResolvedValue([{ id: 'apache', label: 'Apache del sistema', apachePath: '/usr/sbin/httpd', available: false, reason: 'Falta PHP compatible.' }]);
    open(client);
    await waitFor(() => expect(screen.getByRole('button', { name: 'Nuevo dominio' })).toBeEnabled());
    fireEvent.click(screen.getByRole('button', { name: 'Nuevo dominio' }));
    expect(screen.getByLabelText('Tipo de sitio')).toHaveValue('static');
    expect(screen.getByRole('option', { name: 'PHP' })).toBeDisabled();
    expect(screen.getByLabelText('Apache')).toHaveValue('apache');
  });
});
