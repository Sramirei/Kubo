export type Role='web'|'mysql'|'postgres';
export type Package={id:string;role:Role;version:string;platform:string;arch:string;url:string;size:number;sha256:string;stripPrefix:string;license:string;source:string;maxExpanded:number;bundled:boolean};
export type PackageView={package:Package;installed:boolean;available:boolean;needsPassword:boolean;serviceId:string|null;servicePort?:number|null;error:string|null};
export type Step={componentId:string;phase:string;bytes:number;total:number;serviceId:string|null;error:string|null;note:string|null};
export type Job={id:string;status:'running'|'cancelling'|'complete'|'error'|'cancelled';steps:Step[]};
export type Snapshot={needsSetup:boolean;destination:string;packages:PackageView[];job:Job|null;unavailable:string|null};
export type InstallInput={components:string[];webPort:number;mysqlPort:number;postgresPort:number;password:string;consent:boolean};
export type InstallerClient={snapshot():Promise<Snapshot>;start(input:InstallInput):Promise<Snapshot>;cancel(id:string):Promise<Snapshot>;dismiss():Promise<Snapshot>};
