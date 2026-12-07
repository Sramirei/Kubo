export type DomainTarget = { kind: 'php' } | { kind: 'static'; spa: boolean } | { kind: 'proxy'; projectId: string };
export interface DomainInput { domain: string; projectPath: string; port: number; providerId: string; target?: DomainTarget }
export interface DomainConfig extends DomainInput { documentRoot: string }
export interface DomainStatus {
  config: DomainConfig;
  state: 'stopped' | 'php_ready' | 'ready' | 'error';
  url: string;
  resolution: 'browser_localhost' | 'hosts_entry_present' | 'hosts_entry_required' | 'hosts_conflict';
  error: string | null;
}
export interface DomainProvider { id: string; label: string; apachePath: string; available: boolean; reason: string | null }
export interface ResolutionPlan { domain: string; target: string; diff: string; rollback: string; requiresPrivilege: boolean; applied: boolean; instructions: string; action: 'add' | 'remove' | null; revision: string }
export type DetectedSource = 'hosts' | 'apache' | 'nginx' | 'valet';
export interface DetectedDomain { domain: string; sources: DetectedSource[]; originFiles: string[]; documentRoot: string | null; port: number | null; address: string | null; managed: boolean; kuboHostsLine: boolean; importable: boolean; importName: string; note: string | null }
export interface DetectionReport { domains: DetectedDomain[]; scanned: string[]; warnings: string[] }
export interface PhpSettings { memoryLimitMb: number; uploadMaxMb: number; maxExecutionSeconds: number; displayErrors: boolean; timezone: string }
export interface DomainsClient {
  phpSettings(domain: string): Promise<PhpSettings | null>;
  savePhpSettings(domain: string, settings: PhpSettings | null): Promise<void>;
  providers(): Promise<DomainProvider[]>;
  list(): Promise<DomainStatus[]>;
  create(input: DomainInput): Promise<DomainStatus>;
  update(domain: string, input: DomainInput): Promise<DomainStatus>;
  detect(): Promise<DetectionReport>;
  start(domain: string): Promise<DomainStatus>;
  stop(domain: string): Promise<DomainStatus>;
  remove(domain: string): Promise<void>;
  logs(domain: string): Promise<string>;
  resolutionPlan(domain: string): Promise<ResolutionPlan>;
  applyResolution(domain: string, action: 'add' | 'remove', revision: string): Promise<ResolutionPlan>;
  open(domain:string):Promise<void>;
  pickProject(): Promise<string | null>;
}
