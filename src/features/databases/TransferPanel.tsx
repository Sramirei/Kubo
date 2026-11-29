import { useState } from 'react';
import type { CsvPreview, DatabaseClient, TableInfo } from './types';
import { errorMessage } from './client';
import { Action } from './Controls';
export function TransferPanel({ mode, client, connectionId, table, busy, onBusy, confirm, onImported }: {
  mode: 'Importar' | 'Exportar'; client: DatabaseClient; connectionId: string; table: TableInfo; busy: boolean;
  onBusy(value: boolean): void; confirm(message: string): Promise<boolean>; onImported(): Promise<void>;
}) {
  const [csv, setCsv] = useState(''); const [filename, setFilename] = useState('');
  const [preview, setPreview] = useState<CsvPreview | null>(null); const [error, setError] = useState(''); const [notice, setNotice] = useState('');
  const canImport = ['r', 'p'].includes(table.kind);
  async function previewFile(file: File | undefined) {
    setPreview(null); setCsv(''); setError(''); setNotice(''); setFilename(file?.name ?? '');
    if (!file) return;
    if (file.size > 8 * 1024 * 1024) { setError('El CSV supera 8 MiB. Divide el archivo antes de importarlo.'); return; }
    onBusy(true);
    try {
      const text = new TextDecoder('utf-8', { fatal: true }).decode(await file.arrayBuffer());
      const result = await client.previewImport({ connectionId, table, csv: text });
      setCsv(text); setPreview(result);
    } catch (error) { setError(error instanceof TypeError ? 'El archivo no es un CSV UTF-8 válido.' : errorMessage(error)); }
    finally { onBusy(false); }
  }
  async function exportCsv() {
    onBusy(true); setError(''); setNotice('');
    try { const result = await client.exportCsv(connectionId, table); setNotice(result.cancelled ? 'Exportación cancelada.' : `CSV guardado: ${result.rows} registros · ${result.bytes.toLocaleString('es')} bytes.`); }
    catch (error) { setError(errorMessage(error)); } finally { onBusy(false); }
  }
  async function importCsv() {
    if (!preview || !await confirm(`¿Insertar ${preview.rows} registros de ${filename} en ${table.schema}.${table.name}? No se borrarán registros existentes. La importación se confirma aparte de las transacciones del editor SQL.`)) return;
    onBusy(true); setError(''); setNotice('');
    try { const rows = await client.importCsv({ connectionId, table, csv }); setPreview(null); setCsv(''); setNotice(`Importación completada: ${rows} registros.`); await onImported(); }
    catch (error) { setError(errorMessage(error)); } finally { onBusy(false); }
  }
  return <section className="db-transfer" aria-label={`${mode} CSV`}><h2>{mode} {table.schema}.{table.name}</h2>
    {mode === 'Exportar' ? <><p>CSV UTF-8 con encabezados y todos los registros de esta tabla o vista. No se limita a la página ni al filtro del visor y no incluye la estructura.</p><p className="db-help">Los valores se exportan completos. NULL se representa como \N sin comillas; el texto vacío conserva sus comillas. Selecciona el destino en el diálogo de guardado.</p><Action className="db-primary" tip="Guardar todos los registros como CSV en el archivo que elijas" disabled={busy} onClick={() => void exportCsv()}>Guardar CSV…</Action></> : <>
      <p>Inserta registros en la tabla existente a partir de un CSV UTF-8. Revisa la vista previa antes de confirmar.</p><p className="db-help">Máximo 8 MiB y 100.000 registros. La primera fila debe contener nombres de columnas existentes, sin columnas generadas. Una celda \N sin comillas representa NULL. Las columnas omitidas usan las reglas y valores predeterminados de PostgreSQL.</p>
      {!canImport && <p className="db-error">Las vistas no admiten importación desde este formulario. Usa una tabla de destino.</p>}
      <label className="db-file-input">Archivo CSV<input type="file" accept=".csv,text/csv" disabled={busy || !canImport} onChange={event => void previewFile(event.target.files?.[0])} /></label>
      {preview && <><p>{filename} · {preview.rows} registros · {preview.columns.length} columnas</p><div className="db-table-scroll"><table className="db-table"><caption>Vista previa de hasta cinco registros</caption><thead><tr>{preview.columns.map(column => <th key={column}>{column}</th>)}</tr></thead><tbody>{preview.sample.map((row, index) => <tr key={index}>{row.map((value, c) => <td key={c}>{value === '' ? 'Texto vacío' : value}</td>)}</tr>)}</tbody></table></div><Action className="db-primary" tip="Insertar el CSV en una sola transacción; un error revierte toda la importación" disabled={busy || preview.rows === 0} onClick={() => void importCsv()}>Importar {preview.rows} registros</Action></>}
    </>}
    {busy && <p role="status">Procesando archivo…</p>}{error && <p role="alert" className="db-error">{error}</p>}{notice && <p role="status" className="db-notice">{notice}</p>}
  </section>;
}
