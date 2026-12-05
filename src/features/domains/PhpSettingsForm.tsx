import { useState } from 'react';
import type { PhpSettings } from './types';

export const phpDefaults: PhpSettings = { memoryLimitMb: 128, uploadMaxMb: 2, maxExecutionSeconds: 30, displayErrors: false, timezone: '' };

export function PhpSettingsForm({ saved, busy, running, save }: {
  saved: PhpSettings | null; busy: boolean; running: boolean; save(settings: PhpSettings | null): void;
}) {
  const [value, setValue] = useState(saved ?? phpDefaults);
  const number = (key: 'memoryLimitMb' | 'uploadMaxMb' | 'maxExecutionSeconds', label: string, min: number, max: number) =>
    <label>{label}<input type="number" required min={min} max={max} value={value[key]} disabled={busy || running}
      onChange={event => setValue({ ...value, [key]: Number(event.target.value) })} /></label>;
  return <form className="domain-form" onSubmit={event => { event.preventDefault(); save(value); }}>
    <p>{saved ? 'Este dominio usa los valores guardados por Kubo.' : 'Se usan los valores del proveedor. Guardar los reemplaza solo en este dominio.'} El php.ini del proveedor no se modifica.</p>
    {running && <p className="domain-note">Detén el dominio para cambiar estos valores.</p>}
    <div className="domain-fields domain-php-fields">{number('memoryLimitMb', 'Memoria (MB)', 16, 4096)}{number('uploadMaxMb', 'Subida máxima (MB)', 1, 2048)}{number('maxExecutionSeconds', 'Ejecución máxima (s)', 1, 3600)}</div>
    <label>Zona horaria<input value={value.timezone} placeholder="America/Bogota" maxLength={64} pattern="[A-Za-z0-9\/_+\-]*" disabled={busy || running}
      onChange={event => setValue({ ...value, timezone: event.target.value })} /></label>
    <label className="domain-check"><input type="checkbox" checked={value.displayErrors} disabled={busy || running}
      onChange={event => setValue({ ...value, displayErrors: event.target.checked })} />Mostrar errores de PHP en la página</label>
    <div className="domain-form-actions">
      {saved && <button type="button" disabled={busy || running} onClick={() => save(null)}>Volver a los del proveedor</button>}
      <button disabled={busy || running}>Guardar valores PHP</button>
    </div>
  </form>;
}
