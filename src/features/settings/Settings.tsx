import { useEffect, useState } from 'react';
import { invoke, isTauri } from '@tauri-apps/api/core';
import { FolderCog } from 'lucide-react';
import { saveStartSection, startSection } from './preferences';
import './settings.css';

export interface Location { label: string; detail: string; path: string }
const loadLocations = (): Promise<Location[]> => isTauri() ? invoke('app_locations') : Promise.resolve([]);

export function Settings({ sections, locations = loadLocations }: { sections: readonly string[]; locations?: () => Promise<Location[]> }) {
  const [paths, setPaths] = useState<Location[] | null>(null);
  const [start, setStart] = useState(() => startSection() ?? sections[0]);
  const [notice, setNotice] = useState('');
  const [loadError, setLoadError] = useState('');
  useEffect(() => {
    let current = true;
    void locations().then(value => { if (current) setPaths(value); })
      .catch(failure => { if (current) setLoadError(failure instanceof Error ? failure.message : String(failure)); });
    return () => { current = false; };
  }, [locations]);

  async function copy(path: string) {
    try { await navigator.clipboard.writeText(path); setNotice('Ruta copiada.'); }
    catch { setNotice('No se pudo copiar. Selecciona la ruta y cópiala manualmente.'); }
  }

  return <section className="panel preferences" aria-label="Preferencias y carpetas">
    <div className="panel-title"><FolderCog size={21} aria-hidden="true" /><h2>Preferencias y carpetas</h2></div>
    <p><label>Sección al abrir Kubo <select value={start} onChange={event => {
      setStart(event.target.value);
      setNotice(saveStartSection(event.target.value) ? 'Preferencia guardada.' : 'No se pudo guardar la preferencia.');
    }}>{sections.map(name => <option key={name}>{name}</option>)}</select></label></p>
    <h3>Dónde guarda Kubo sus archivos</h3>
    {loadError ? <p role="alert" className="settings-error">No se pudieron leer las carpetas. {loadError}</p> : !paths ? <p role="status">Localizando carpetas…</p> : !paths.length ? <p>Las rutas se muestran en la aplicación de escritorio.</p>
      : <dl>{paths.map(item => <div key={item.label}><dt>{item.label}</dt><dd><code>{item.path}</code> <button type="button" aria-label={`Copiar ruta de ${item.label}`} onClick={() => void copy(item.path)}>Copiar</button><br /><small>{item.detail}</small></dd></div>)}</dl>}
    <p>Los puertos y registros se consultan en cada servicio y dominio. Kubo no pide cuenta.</p>
    {notice && <p role="status">{notice}</p>}
  </section>;
}
