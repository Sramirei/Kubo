export type Kind='postgres'|'apache'|'mysql';
export type ServiceConfig={id:string;name:string;providerId:string;kind:Kind;port:number;user:string;major:string};
export type Service={config:ServiceConfig;state:'preparing'|'starting'|'running'|'stopping'|'stopped'|'error';healthy:boolean;error:string|null;url:string|null};
export type Provider={id:string;label:string;kind:Kind;major:string};
export type Provision={name:string;providerId:string;port:number;password:string};
export type ServiceAction='start'|'stop'|'restart';
export type ServicesClient={open(id:string):Promise<void>;list():Promise<Service[]>;providers():Promise<Provider[]>;provision(input:Provision):Promise<Service>;action(id:string|null,action:ServiceAction):Promise<{id:string;error:string|null}[]>;logs(id:string):Promise<string>};
export const SERVICE_CONNECTION_EVENT='kubo:owned-service-connection';

let pendingConnection:ServiceConfig|undefined;
export function requestServiceConnection(config:ServiceConfig){pendingConnection=config;window.dispatchEvent(new CustomEvent(SERVICE_CONNECTION_EVENT,{detail:config}));}
export function takeServiceConnection(kind:Kind){if(pendingConnection?.kind!==kind)return undefined;const config=pendingConnection;pendingConnection=undefined;return config;}
