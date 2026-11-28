export interface ServiceReport {
  id: string;
  name: string;
  kind: 'server' | 'runtime' | 'database';
  binaryStatus: 'detected' | 'not_found' | 'unknown';
  executable: string | null;
  version: string | null;
  processStatus: 'unknown';
  ownership: 'external';
  port: number | null;
  portStatus: 'open' | 'closed' | 'unknown' | null;
  diagnostic: string | null;
  source: string | null;
  installations: Array<{ executable: string; source: string; version: string | null }>;
  healthStatus: 'accepting' | 'rejecting' | 'not_responding' | 'unknown';
  healthDetail: string | null;
}

export interface EnvironmentReport {
  platform: string;
  architecture: string;
  inspectedAt: number;
  services: ServiceReport[];
}

export type InspectEnvironment = () => Promise<EnvironmentReport>;
