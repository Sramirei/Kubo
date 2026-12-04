export type Selection = {kind:'connection';connectionId:string}|{kind:'table';connectionId:string;schema:string;table:string}|{kind:'domain';domain:string};
export interface Resource {id:string;label:string;kind:string}
export interface Agent {id:string;name:string;environment:boolean;proposals:boolean;resources:Resource[];lastSeen:number|null}
export interface Proposal {id:string;clientId:string;agent:string;connectionId:string;destination:string;title:string;sql:string;status:string}
export interface Snapshot {enabled:boolean;clients:Agent[];proposals:Proposal[];activity:{at:number;clientId:string;tool:string;succeeded:boolean}[]}
export interface Grant {name:string;environment:boolean;proposals:boolean;selections:Selection[]}
export interface Available {selection:Selection;label:string}
export interface AgentsClient {
 snapshot():Promise<Snapshot>;enable(enabled:boolean):Promise<Snapshot>;available():Promise<Available[]>;create(input:Grant):Promise<Snapshot>;revoke(id:string):Promise<Snapshot>;configuration(id:string):Promise<{json:string;toml:string}>;proposal(id:string,open:boolean):Promise<Proposal>;
}
export function snapshotValue(value:unknown):Snapshot {
 if(!value||typeof value!=='object')throw new Error('La respuesta de agentes no es válida.');
 const v=value as Snapshot;
 if(typeof v.enabled!=='boolean'||!Array.isArray(v.clients)||!Array.isArray(v.proposals)||!Array.isArray(v.activity)||v.clients.some(c=>!c||typeof c.id!=='string'||typeof c.name!=='string'||!Array.isArray(c.resources))||v.proposals.some(p=>!p||typeof p.id!=='string'||typeof p.sql!=='string'||typeof p.connectionId!=='string'))throw new Error('La respuesta de agentes no es válida.');
 return v;
}
