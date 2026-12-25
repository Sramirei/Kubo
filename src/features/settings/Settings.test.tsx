import { fireEvent, render, screen } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import { Settings } from './Settings';
import { startSection } from './preferences';

afterEach(() => window.localStorage.clear());
const locations = async () => [{ label: 'Dominios locales', detail: 'Configuración por dominio.', path: '/data/domains' }];

it('shows real folders and remembers the start section', async () => {
  render(<Settings sections={['Inicio', 'Proyectos']} locations={locations} />);
  expect(await screen.findByText('/data/domains')).toBeVisible();
  fireEvent.change(screen.getByLabelText('Sección al abrir Kubo'), { target: { value: 'Proyectos' } });
  expect(startSection()).toBe('Proyectos');
});

it('reports a failed folder lookup instead of blaming the web view', async () => {
  render(<Settings sections={['Inicio']} locations={async () => { throw new Error('Sin permiso.'); }} />);
  expect(await screen.findByRole('alert')).toHaveTextContent('Sin permiso.');
  expect(screen.queryByText(/se muestran en la aplicación de escritorio/)).not.toBeInTheDocument();
});
