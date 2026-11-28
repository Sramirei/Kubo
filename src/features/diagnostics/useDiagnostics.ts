import { useCallback, useEffect, useState } from 'react';
import type { EnvironmentReport, InspectEnvironment } from './types';

type DiagnosticState =
  | { status: 'loading'; report: null; error: null }
  | { status: 'ready'; report: EnvironmentReport; error: null }
  | { status: 'error'; report: null; error: string };

export function useDiagnostics(inspect: InspectEnvironment) {
  const [state, setState] = useState<DiagnosticState>({ status: 'loading', report: null, error: null });
  const [requestId, setRequestId] = useState(0);

  useEffect(() => {
    let cancelled = false;
    // Normalize synchronous adapter errors and ignore late results after refresh/unmount.
    Promise.resolve().then(inspect).then(
      report => { if (!cancelled) setState({ status: 'ready', report, error: null }); },
      error => {
        if (!cancelled) setState({ status: 'error', report: null,
          error: typeof error === 'string' ? error : error instanceof Error ? error.message : 'No se pudo revisar el entorno. Intenta actualizar el diagnóstico.' });
      },
    );
    return () => { cancelled = true; };
  }, [inspect, requestId]);

  const refresh = useCallback(() => {
    setState({ status: 'loading', report: null, error: null });
    setRequestId(previous => previous + 1);
  }, []);
  return { ...state, refresh };
}
