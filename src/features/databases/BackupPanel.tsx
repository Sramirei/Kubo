import { Tooltip } from '../../Tooltip';
import { useEffect, useRef, useState, type FormEvent } from 'react';
import { errorMessage } from './client';

export interface BackupJob {
  id: string;
  kind: 'backup' | 'restore';
  phase: 'preparing' | 'dumping' | 'validating' | 'creating' | 'restoring' | 'finalizing' | 'cancelling' | 'completed' | 'cancelled' | 'failed';
  bytes: number | null;
  database: string;
  error: string | null;
}

export interface BackupClient {
  startBackup(connectionId: string): Promise<BackupJob | null>;
  startRestore(connectionId: string, target: string, confirmation: string): Promise<BackupJob | null>;
  backupStatus(jobId: string): Promise<BackupJob>;
  cancelBackup(jobId: string): Promise<BackupJob>;
}

const terminal = (job: BackupJob) => ['completed', 'cancelled', 'failed'].includes(job.phase);
const phases = {
  preparing: 'Buscando herramientas PostgreSQL compatibles…',
  dumping: 'Escribiendo el respaldo…',
  validating: 'Validando el archivo…',
  creating: 'Preparando una base nueva…',
  restoring: 'Restaurando estructura y datos…',
  finalizing: 'Finalizando la operación…',
  cancelling: 'Cancelando y limpiando los recursos de la operación…',
  cancelled: 'Operación cancelada.',
};

function jobMessage(job: BackupJob) {
  const bytes = job.bytes === null ? '' : ` · ${job.bytes.toLocaleString('es')} bytes`;
  if (job.phase === 'completed') {
    return job.kind === 'backup' ? `Respaldo guardado${bytes}.` : `Base restaurada: ${job.database}.`;
  }
  if (job.phase === 'failed') return '';
  return `${phases[job.phase]}${bytes}`;
}

export function BackupPanel({ client, connectionId, database, busy, onBusy, onRestored }: {
  client: BackupClient;
  connectionId: string;
  database: string;
  busy: boolean;
  onBusy(value: boolean): void;
  onRestored(): Promise<void>;
}) {
  const [target, setTarget] = useState('');
  const [confirmation, setConfirmation] = useState('');
  const [job, setJob] = useState<BackupJob | null>(null);
  const [choosing, setChoosing] = useState(false);
  const [requestingCancel, setRequestingCancel] = useState(false);
  const [error, setError] = useState('');
  const mounted = useRef(false);
  const working = useRef(false);
  const current = useRef<BackupJob | null>(null);
  const tooLong = new TextEncoder().encode(target).byteLength > 63;
  const nameInUse = [database, 'postgres', 'template0', 'template1'].includes(target);
  const valid = target.trim() === target && target !== '' && !tooLong && !nameInUse && target === confirmation;
  const locked = busy || choosing || (job !== null && !terminal(job));

  useEffect(() => {
    mounted.current = true;
    return () => { mounted.current = false; };
  }, []);

  function show(next: BackupJob) {
    current.current = next;
    if (mounted.current) setJob(next);
  }

  async function start(operation: () => Promise<BackupJob | null>) {
    if (working.current) return;
    working.current = true;
    setError('');
    setJob(null);
    setChoosing(true);
    onBusy(true);
    try {
      const initial = await operation();
      if (mounted.current) setChoosing(false);
      if (!initial) return;
      show(initial);
      while (current.current && !terminal(current.current)) {
        if (!mounted.current) {
          await client.cancelBackup(initial.id);
          return;
        }
        await new Promise(resolve => setTimeout(resolve, 400));
        try {
          const next = await client.backupStatus(initial.id);
          if (current.current && !terminal(current.current) &&
            (current.current.phase !== 'cancelling' || terminal(next) || next.phase === 'cancelling')) {
            show(next);
          }
          if (mounted.current) setError('');
        } catch (error) {
          if (mounted.current) setError(`No se pudo actualizar el progreso. ${errorMessage(error)}`);
        }
      }
      if (mounted.current && current.current?.kind === 'restore' && current.current.phase === 'completed') {
        setTarget('');
        setConfirmation('');
        try {
          await onRestored();
        } catch {
          if (mounted.current) setError('La base se restauró. Actualiza el catálogo para verla.');
        }
      }
    } catch (error) {
      if (mounted.current) setError(errorMessage(error));
    } finally {
      if (mounted.current) setChoosing(false);
      onBusy(false);
      working.current = false;
    }
  }

  async function cancel() {
    if (!job || requestingCancel) return;
    setRequestingCancel(true);
    try {
      const next = await client.cancelBackup(job.id);
      if (current.current?.id === next.id && !terminal(current.current)) show(next);
    } catch (error) {
      if (mounted.current) setError(errorMessage(error));
    } finally {
      if (mounted.current) setRequestingCancel(false);
    }
  }

  function restore(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (valid && !locked) void start(() => client.startRestore(connectionId, target, confirmation));
  }

  return <section className="db-operations" aria-label="Respaldos PostgreSQL">
    <h2>Respaldos PostgreSQL</h2>
    <div>
      <h3>Respaldar {database}</h3>
      <p>Guarda la estructura y los datos de esta base en un archivo PostgreSQL. Elige un nombre de archivo disponible.</p>
      <button type="button" className="db-primary" disabled={locked} onClick={() => void start(() => client.startBackup(connectionId))}>Guardar respaldo…</button>
    </div>
    <form onSubmit={restore}>
      <h3>Restaurar en una base nueva</h3>
      <p id="db-backup-source-help">Elige un respaldo de origen confiable. PostgreSQL ejecuta el SQL del archivo durante la restauración.</p>
      <label>Nombre de la base nueva
        <input value={target} maxLength={63} required aria-describedby="db-backup-name-help" disabled={locked}
          onChange={event => { setTarget(event.target.value); setConfirmation(''); }} />
      </label>
      <p id="db-backup-name-help" className="db-help">
        {nameInUse ? 'Elige un nombre disponible para la base nueva.' : 'Hasta 63 bytes y sin espacios al inicio ni al final.'}
      </p>
      <label>Repite el nombre para confirmar
        <input value={confirmation} maxLength={63} required autoComplete="off" disabled={locked}
          onChange={event => setConfirmation(event.target.value)} />
      </label>
      <Tooltip content={locked ? 'Espera a que termine la operación de respaldo o la selección de archivo.' : 'Introduce un nombre de base nuevo, de hasta 63 bytes, y repítelo exactamente para habilitar la restauración.'}><button type="submit" disabled={locked || !valid}>Elegir respaldo y restaurar…</button></Tooltip>
    </form>
    {(choosing || (job && job.phase !== 'failed')) &&
      <p role="status">{choosing ? 'Esperando la selección de archivo…' : job && jobMessage(job)}</p>}
    {(error || job?.error) && <p role="alert" className="db-error">{[job?.error, error].filter(Boolean).join(' ')}</p>}
    {job && !terminal(job) && job.phase !== 'finalizing' &&
      <button type="button" disabled={requestingCancel || job.phase === 'cancelling'} onClick={() => void cancel()}>Cancelar operación</button>}
  </section>;
}
