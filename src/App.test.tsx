import { fireEvent, render, screen, within } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { App } from './App';
import type { EnvironmentReport } from './features/diagnostics/types';

const report: EnvironmentReport = {
  platform: 'macos', architecture: 'aarch64', inspectedAt: 1795874400000,
  services: [{ id: 'mysql', name: 'MySQL', kind: 'database', binaryStatus: 'detected',
    executable: '/usr/local/bin/mysqld', version: null, processStatus: 'unknown',
    ownership: 'external', port: 3306, portStatus: 'open', diagnostic: null,
    source: 'PATH', installations: [], healthStatus: 'unknown', healthDetail: null }],
};

describe('environment dashboard', () => {
  it('shows the installed provider, version and verified PostgreSQL readiness', async () => {
    const postgres: EnvironmentReport = { ...report, services: [{ ...report.services[0], id: 'postgresql', name: 'PostgreSQL',
      port: 5432, source: 'PostgreSQL (instalador)', version: '18.6', healthStatus: 'accepting',
      healthDetail: 'pg_isready confirma disponibilidad; no se consultan datos.' }] };
    render(<App inspect={async () => postgres} />);
    expect(await screen.findByText('v18.6')).toBeInTheDocument();
    expect(screen.getByText('PostgreSQL (instalador)')).toBeInTheDocument();
    expect(screen.getByText('Acepta conexiones')).toBeInTheDocument();
  });
  it('shows loading without sample services', () => {
    render(<App inspect={() => new Promise(() => {})} />);
    expect(screen.getByRole('status')).toHaveTextContent('Revisando tu entorno');
    expect(screen.queryByText('MySQL')).not.toBeInTheDocument();
  });

  it('filters runtime navigation and counts only the visible installations', async () => {
    const environment: EnvironmentReport = { ...report, services: [...report.services, {
      ...report.services[0], id: 'node', name: 'Node.js', kind: 'runtime', source: 'NVM',
      version: '22.23.2', port: null, portStatus: null,
    }] };
    render(<App inspect={async () => environment} />);
    await screen.findByRole('heading', { name: 'Node.js' });
    fireEvent.click(screen.getByRole('button', { name: 'Lenguajes' }));
    expect(screen.queryByRole('heading', { name: 'MySQL' })).not.toBeInTheDocument();
    expect(screen.getByText('1 detectados')).toBeInTheDocument();
    expect(screen.getByText('Runtime disponible')).toBeInTheDocument();
  });

  it('does not equate an open port with an active service', async () => {
    render(<App inspect={async () => report} />);
    expect(await screen.findByRole('heading', { name: 'MySQL' })).toBeInTheDocument();
    expect(screen.getByText('Puerto 3306 abierto')).toBeInTheDocument();
    expect(screen.getByText('Estado del servicio desconocido')).toBeInTheDocument();
    expect(screen.queryByText(/1 activo/)).not.toBeInTheDocument();
    expect(screen.getByRole('button', { name: /Iniciar propios/ })).toBeDisabled();
    expect(screen.getByText('Versión sin verificar')).toBeInTheDocument();
  });

  it('hides absent and unverified installations at home but retains installed tools without a responding port', async () => {
    const environment: EnvironmentReport = { ...report, services: [
      { ...report.services[0], portStatus: 'closed', healthStatus: 'not_responding' },
      { ...report.services[0], id: 'mongodb', name: 'MongoDB', binaryStatus: 'not_found', executable: null },
      { ...report.services[0], id: 'apache', name: 'Apache', binaryStatus: 'unknown', executable: null },
    ] };
    render(<App inspect={async () => environment} />);
    await screen.findByRole('heading', { name: 'MySQL' });
    expect(screen.getByText('Puerto 3306 sin respuesta')).toBeInTheDocument();
    expect(screen.queryByRole('heading', { name: 'MongoDB' })).not.toBeInTheDocument();
    expect(screen.queryByRole('heading', { name: 'Apache' })).not.toBeInTheDocument();
    expect(screen.getByText('1 detectados')).toBeInTheDocument();
    fireEvent.change(screen.getByRole('searchbox'), { target: { value: 'mongo' } });
    expect(screen.getByText('No hay coincidencias')).toBeInTheDocument();
    expect(screen.queryByRole('heading', { name: 'MongoDB' })).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: 'Herramientas' }));
    expect(screen.getByRole('heading', { name: 'MongoDB' })).toBeInTheDocument();
    expect(screen.getByRole('heading', { name: 'Apache' })).toBeInTheDocument();
  });

  it('shows an installation empty state and refreshes it when a tool is detected', async () => {
    const inspect = vi.fn().mockResolvedValueOnce({ ...report, services: [
      { ...report.services[0], binaryStatus: 'not_found', executable: null },
    ] }).mockResolvedValueOnce(report);
    render(<App inspect={inspect} />);
    expect(await screen.findByText('No se detectaron herramientas instaladas')).toBeInTheDocument();
    expect(screen.queryByText('No hay coincidencias')).not.toBeInTheDocument();
    expect(screen.queryByRole('heading', { name: 'MySQL' })).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: 'Actualizar diagnóstico' }));
    expect(await screen.findByRole('heading', { name: 'MySQL' })).toBeInTheDocument();
    expect(screen.queryByText('No se detectaron herramientas instaladas')).not.toBeInTheDocument();
  });

  it('recovers from an inspection error with retry', async () => {
    const inspect = vi.fn().mockRejectedValueOnce(new Error('Sin acceso al diagnóstico.'))
      .mockResolvedValueOnce(report);
    render(<App inspect={inspect} />);
    expect(await screen.findByRole('alert')).toHaveTextContent('Sin acceso al diagnóstico.');
    fireEvent.click(screen.getByRole('button', { name: 'Reintentar' }));
    expect(await screen.findByRole('heading', { name: 'MySQL' })).toBeInTheDocument();
  });

  it('clears stale results when a subsequent inspection fails', async () => {
    const inspect = vi.fn().mockResolvedValueOnce(report).mockRejectedValueOnce(new Error('No disponible'));
    render(<App inspect={inspect} />);
    await screen.findByRole('heading', { name: 'MySQL' });
    fireEvent.click(screen.getByRole('button', { name: 'Actualizar diagnóstico' }));
    await screen.findByRole('alert');
    expect(screen.queryByRole('heading', { name: 'MySQL' })).not.toBeInTheDocument();
  });

  it('filters services and recovers from an empty search', async () => {
    render(<App inspect={async () => report} />);
    await screen.findByRole('heading', { name: 'MySQL' });
    const search = screen.getByRole('searchbox');
    fireEvent.change(search, { target: { value: 'apache' } });
    expect(screen.getByText('No hay coincidencias')).toBeInTheDocument();
    fireEvent.change(search, { target: { value: 'mysql' } });
    expect(screen.getByRole('heading', { name: 'MySQL' })).toBeInTheDocument();
  });

  it('navigates to honest future sections and focuses search with Ctrl+K', async () => {
    render(<App inspect={async () => report} />);
    await screen.findByRole('heading', { name: 'MySQL' });
    fireEvent.click(within(screen.getByRole('navigation')).getByRole('button', { name: 'Catálogo' }));
    expect(screen.getByRole('heading', { name: 'Catálogo' })).toBeInTheDocument();
    expect(screen.getByText('La instalación real requiere la aplicación de escritorio. Esta vista web no accede al sistema.')).toBeInTheDocument();
    fireEvent.keyDown(window, { key: 'k', ctrlKey: true });
    expect(screen.getByRole('searchbox')).toHaveFocus();
  });

  it('explains navigation on hover and keyboard focus and dismisses help with Escape', async () => {
    render(<App inspect={async () => report} />);
    await screen.findByRole('heading', { name: 'MySQL' });
    const catalog = within(screen.getByRole('navigation')).getByRole('button', { name: 'Catálogo' });
    fireEvent.mouseEnter(catalog);
    expect(screen.getByRole('tooltip')).toHaveTextContent('Instala componentes verificados y prepara instancias propias con el asistente.');
    expect(catalog).toHaveAccessibleDescription(screen.getByRole('tooltip').textContent!);
    fireEvent.keyDown(window, { key: 'Escape' });
    expect(screen.queryByRole('tooltip')).not.toBeInTheDocument();
    fireEvent.focus(catalog);
    expect(screen.getByRole('tooltip')).toBeInTheDocument();
    fireEvent.click(catalog);
    expect(screen.queryByRole('tooltip')).not.toBeInTheDocument();
    expect(screen.getByRole('heading', { name: 'Catálogo' })).toBeInTheDocument();
  });

  it('keeps diagnostic disclosure functional with mouse and keyboard help', async () => {
    render(<App inspect={async () => report} />);
    await screen.findByRole('heading', { name: 'MySQL' });
    const summary = screen.getByText('Ver diagnóstico').closest('summary')!;
    fireEvent.focus(summary);
    expect(summary).toHaveAccessibleDescription(/Muestra la ruta del ejecutable/);
    fireEvent.click(summary);
    expect(summary.closest('details')).toHaveAttribute('open');
    expect(screen.queryByRole('tooltip')).not.toBeInTheDocument();
  });

  it('does not describe the whole app as a read-only diagnostic', async () => {
    render(<App inspect={async () => report} />);
    await screen.findByRole('heading', { name: 'MySQL' });
    expect(screen.queryByText('Diagnóstico de solo lectura')).not.toBeInTheDocument();
  });

});
