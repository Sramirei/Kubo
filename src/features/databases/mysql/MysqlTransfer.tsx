import { useEffect, useRef, useState } from 'react';
import { errorMessage } from '../client';
import type { MysqlClient, MysqlTransferStatus } from './client';

const phases: Record<MysqlTransferStatus['phase'], string> = {
  selecting: 'Seleccionando archivo',
  preparing: 'Preparando transferencia',
  exporting: 'Exportando datos',
  importing: 'Importando datos',
  backingUp: 'Guardando respaldo',
  creatingTables: 'Creando tablas',
  restoringData: 'Restaurando registros',
  restoringObjects: 'Restaurando objetos',
  finalizing: 'Confirmando cambios',
  cancelling: 'Cancelando y comprobando el servidor',
  completed: 'Transferencia completada',
  cancelled: 'Transferencia cancelada',
  failed: 'Transferencia interrumpida',
};

let nextTransfer = 0;

export function useMysqlTransfer(client: MysqlClient, connectionId: string) {
  const active = useRef<string | null>(null);
  const [operationId, setOperationId] = useState<string | null>(null);
  const [observed, setObserved] = useState<MysqlTransferStatus | null>(null);
  const [error, setError] = useState<string | null>(null);
  const progress = observed?.operationId === operationId ? observed : null;

  useEffect(() => {
    if (!operationId) return;
    let current = true;
    let inFlight = false;

    async function update() {
      if (!operationId || inFlight) return;
      inFlight = true;
      try {
        const status = await client.transferStatus(connectionId, operationId);
        if (current && status) setObserved(status);
      } catch (failure) {
        if (current) setError(errorMessage(failure));
      } finally {
        inFlight = false;
      }
    }

    void update();
    const timer = window.setInterval(() => void update(), 250);
    return () => {
      current = false;
      window.clearInterval(timer);
    };
  }, [client, connectionId, operationId]);

  async function start(run: (operationId: string) => Promise<number | null>) {
    if (active.current) throw new Error('Espera a que termine la transferencia actual.');
    const id = `mysql-transfer-${Date.now()}-${++nextTransfer}`;
    active.current = id;
    setOperationId(id);
    setError(null);
    try {
      return await run(id);
    } finally {
      active.current = null;
      setOperationId(null);
    }
  }

  async function cancel() {
    if (!operationId || !progress?.cancellable) return;
    try {
      await client.cancelTransfer(connectionId, operationId);
    } catch (failure) {
      setError(errorMessage(failure));
    }
  }

  return { operationId, progress, error, start, cancel };
}

export function MysqlTransferProgress({ transfer }: {transfer: ReturnType<typeof useMysqlTransfer>}) {
  if (!transfer.operationId) return null;
  const status = transfer.progress;
  return <div className="db-operation-bar mysql-transfer-progress">
    <span role="status" aria-live="polite">{status ? `${phases[status.phase]} · ${status.rows} filas procesadas` : 'Preparando selector de archivo…'}</span>
    {status?.cancellable && <button type="button" onClick={() => void transfer.cancel()}>Cancelar transferencia</button>}
    {transfer.error && <p role="alert" className="db-error">{transfer.error}</p>}
  </div>;
}
