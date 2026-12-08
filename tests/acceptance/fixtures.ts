// Renderer-only fixtures for the acceptance and UI audit suites.
// They emulate IPC answers so every screen can be inspected; they are NOT evidence that native adapters work.
import type { Page } from '@playwright/test';

export const SECTIONS = ['Inicio', 'Proyectos', 'Bases de datos', 'Catálogo', 'Lenguajes', 'Dominios locales', 'Herramientas', 'Configuración'] as const;
export type Section = (typeof SECTIONS)[number];

export interface BridgeOptions {
  firstRun?: boolean;
  agentProposal?: boolean;
  agentPlan?: boolean;
  ownedInstances?: boolean;
  /** Report a machine with detected services (true) or a clean machine (false). */
  withServices?: boolean;
  /** Return an empty list of domains. */
  noDomains?: boolean;
}

/** Installs a Tauri bridge that records every call in window.__calls and never throws for unknown commands. */
export async function installBridge(page: Page, options: BridgeOptions = {}) {
  await page.addInitScript((opts: BridgeOptions) => {
    const calls: Array<{ command: string; args: unknown }> = [];
    const unknown = new Set<string>();
    const columns = [
      { name: 'id', dataType: 'bigint', nullable: false, defaultValue: 'identity', primaryKey: true, generated: true, typeSql: 'pg_catalog.int8' },
      { name: 'nombre', dataType: 'text', nullable: false, defaultValue: null, primaryKey: false, generated: false, typeSql: 'pg_catalog.text' },
    ];
    const service = (id: string, name: string, kind: string, version: string | null, detected: boolean, port: number | null) => ({
      id, name, kind, binaryStatus: detected ? 'detected' : 'not_found', executable: detected ? `/fixture/${id}` : null, version,
      processStatus: 'unknown', ownership: 'external', port, portStatus: port ? 'closed' : null, diagnostic: null, source: detected ? 'Fixture' : null,
      installations: detected ? [{ executable: `/fixture/${id}`, source: 'Fixture', version }] : [], healthStatus: 'unknown', healthDetail: null,
    });
    const services = opts.withServices
      ? [service('apache', 'Apache', 'server', '2.4.56', true, 80), service('php', 'PHP', 'runtime', '8.2.4', true, null),
         service('postgres', 'PostgreSQL', 'database', '16.4', true, 5432), service('mariadb', 'MariaDB', 'database', '10.4', true, 3306),
         service('node', 'Node.js', 'runtime', '22.1', true, null)]
      : [service('apache', 'Apache', 'server', null, false, 80), service('php', 'PHP', 'runtime', null, false, null),
         service('postgres', 'PostgreSQL', 'database', null, false, 5432), service('mariadb', 'MariaDB', 'database', null, false, 3306)];
    const answers: Record<string, unknown> = {
      inspect_environment: { platform: 'fixture', architecture: 'test', inspectedAt: Date.now(), services },
      service_open: null, service_list: [], service_providers: [{id:'pg-fixture',label:'PostgreSQL fixture',kind:'postgres',major:'18'}],
      db_profiles: [], sqlite_profiles: [], mysql_profiles: [], mongo_profiles: [], mongo_remember: [], mongo_forget: [],
      db_connect: { id: 'pg', name: 'Fixture PG', host: '127.0.0.1', port: 5432, database: 'fixture_ui', user: 'test', version: 'fixture' },
      db_remember_connection: [], db_server_catalog: { databases: [{ name: 'fixture_ui', owner: 'test', connectable: true }], schemas: ['public', 'empty_schema'] },
      db_catalog: [{ schema: 'public', name: 'registros', kind: 'r' }, { schema: 'public', name: 'vista_registros', kind: 'v' }],
      db_structure_catalog: { columns, indexes: [{ name: 'registros_pkey', definition: 'CREATE UNIQUE INDEX registros_pkey ON public.registros (id)', unique: true, primary: true, valid: true, constraintBacked: true }], constraints: [], editable: true },
      db_read: { columns, rows: [{ cells: [{ value: '1', truncated: false }, { value: 'Ana', truncated: false }], identity: { tableoid: '1', ctid: '1', xmin: '1' } }, { cells: [{ value: '2', truncated: false }, { value: 'Luis', truncated: false }], identity: { tableoid: '1', ctid: '2', xmin: '1' } }], offset: 0, hasMore: false, editable: true },
      db_roles: [{ name: 'fixture_reader', login: false, superuser: false, inherit: true, createDb: false, createRole: false, memberships: [] }],
      db_programmable_objects: [], db_relation_graph: [],
      query_library_read: { favorites: [], historyEnabled: false, history: [] },
      query_library_change: { favorites: [], historyEnabled: false, history: [] },
      domain_list: opts.noDomains ? [] : [{ config: { domain: 'fixture.localhost', projectPath: '/fixture/app', documentRoot: '/fixture/app/public', port: 8088, providerId: 'fixture' }, state: 'php_ready', url: 'http://fixture.localhost:8088/', resolution: 'browser_localhost', error: null }],
      project_list: [], app_locations: [], domain_php_settings: null,
      domain_detect: { domains: [], scanned: [], warnings: [] },
      domain_resolution_plan: { domain: 'fixture.test', target: '/etc/hosts', diff: '+127.0.0.1 fixture.test # kubo-domain:fixture.test', rollback: 'Eliminar la línea marcada', requiresPrivilege: true, applied: false, instructions: 'Revisa la línea propuesta.', action: 'add', revision: '0'.repeat(64) },
      domain_providers: [{ id: 'fixture', label: 'Apache/PHP de prueba', apachePath: '/fixture/httpd', available: true, reason: null }],
      sqlite_create: { id: 'sqlite-fx', name: 'fixture.sqlite', path: '/fixture/fixture.sqlite', readOnly: false },
      sqlite_open: { id: 'sqlite-fx', name: 'fixture.sqlite', path: '/fixture/fixture.sqlite', readOnly: false },
      sqlite_catalog: [{ name: 'notas', kind: 'table', withoutRowid: false, strict: false }],
      sqlite_save_profile: { id: 'sqlite-profile-fx', name: 'fixture.sqlite', path: '/fixture/fixture.sqlite', readOnly: false },
      mysql_catalog: [{ name: 'fixture_db', tables: [{ name: 'notas', kind: 'BASE TABLE', engine: 'InnoDB' }] }],
      mongo_connect: { id: 'mongo-fx', host: '127.0.0.1', port: 27017, username: null, authDatabase: 'admin' },
      mongo_catalog: { databases: ['fixture'], collections: [{ name: 'notas', kind: 'collection', writable: true }] },
    };
    const proposal={id:'proposal-fixture',clientId:'agent-fixture',agent:'Codex',connectionId:'pg',destination:'Fixture PG / fixture_ui (qa@127.0.0.1:5432) / public.registros',title:'Propuesta fixture',sql:'SELECT proposed_draft',status:'pending'};
    const agentPlan:import('../../src/features/agents/types').Operation={id:'plan-fixture',operationId:null,clientId:'agent-fixture',agent:'Codex',project:'Proyecto · Tienda',action:'apply',status:'awaitingApproval',runtime:{script:'dev',port:5173,starts:true,argv:['/opt/homebrew/Cellar/node/24.0.0/bin/node','/Users/fixture/Library/Application Support/dev.kubo.desktop/project-runtimes/0123456789abcdef/vite.mjs','--port','5173'],files:['package.json','package-lock.json','vite.config.ts']},domain:{name:'tienda.localhost',port:8088,type:'proxy',folder:'/Users/fixture/proyectos/una-carpeta-con-un-nombre-bastante-largo/tienda',creates:true},stops:[],steps:[],url:null,error:null,detail:null};
    let mcpState:import('../../src/features/agents/types').Snapshot={enabled:!!opts.agentProposal||!!opts.agentPlan,clients:[],proposals:opts.agentProposal?[proposal]:[],activity:[],operations:opts.agentPlan?[agentPlan]:[]};
    let owned:import('../../src/features/services/types').Service[]=[];
    let installer:import('../../src/features/installer/types').Snapshot={needsSetup:!!opts.firstRun,destination:'/fixture/Kubo/components',unavailable:null,job:null,packages:([['web','Apache 2.4.71 / PHP 8.4.28'],['mysql','8.4.13.1'],['postgres','18.7']] as const).map(([role,version])=>({package:{id:`fixture-${role}`,role,version,platform:'macos',arch:'aarch64',url:'fixture.tar.gz',size:31000000,sha256:'0'.repeat(64),stripPrefix:'',license:'Fixture license',source:'https://fixture.invalid',maxExpanded:500000000,bundled:role==='web'},installed:false,available:true,needsPassword:role!=='web',serviceId:null,servicePort:null,error:null}))};
    const bridge = {
      metadata: { currentWindow: { label: 'main' } },
      transformCallback: () => 1, unregisterCallback: () => {},
      invoke: async (command: string, args: Record<string, unknown> = {}) => {
        if(command==='installer_snapshot')return installer;
        if(command==='installer_dismiss'){installer={...installer,needsSetup:false};return installer;}
        if(command==='installer_start'){const input=args.input as import('../../src/features/installer/types').InstallInput;if(!input.consent)throw new Error('Consentimiento requerido');installer={...installer,needsSetup:false,job:{id:'fixture-job',status:'complete',steps:input.components.map(componentId=>({componentId,phase:'complete',bytes:31000000,total:31000000,serviceId:'fixture-service',error:null,note:null}))}};return installer;}
        if(command==='installer_cancel'){installer={...installer,job:installer.job?{...installer.job,status:'cancelled'}:null};return installer;}
        if (command.startsWith('plugin:event|')) return 1;
        calls.push({ command, args });
        if(opts.ownedInstances&&command==='service_list')return owned;
        if(opts.ownedInstances&&command==='service_provision'){const input=args.input as import('../../src/features/services/types').Provision;const item:import('../../src/features/services/types').Service={config:{id:'a'.repeat(32),name:input.name,providerId:input.providerId,kind:'postgres',port:input.port,user:'fixture_user',major:'18'},state:'stopped',healthy:false,error:null,url:null};owned=[...owned,item];return item;}
        if(opts.ownedInstances&&command==='service_action'){owned=owned.map(item=>!args.id||item.config.id===args.id?{...item,state:args.action==='stop'?'stopped':'running',healthy:args.action!=='stop'}:item);return owned.filter(item=>!args.id||item.config.id===args.id).map(item=>({id:item.config.id,error:null}));}
        if(opts.ownedInstances&&command==='service_logs')return 'Fixture: registro de instancia propia';
        if(command==='mcp_snapshot')return mcpState;
        if(command==='mcp_enable'){mcpState={...mcpState,enabled:!!args.enabled};return mcpState;}
        if(command==='mcp_available')return [{selection:{kind:'table',connectionId:'pg',schema:'public',table:'registros'},label:'public.registros'}];
        if(command==='mcp_create'){const g=args.input as import('../../src/features/agents/types').Grant;mcpState={...mcpState,clients:[...mcpState.clients,{id:'agent-fixture',name:g.name,environment:g.environment,proposals:g.proposals,resources:g.selections.map((_,i)=>({id:`resource-${i}`,label:'Seleccionado',kind:'table'})),lastSeen:null}]};return mcpState;}
        if(command==='mcp_revoke'){mcpState={...mcpState,clients:mcpState.clients.filter(c=>c.id!==args.id),proposals:[]};return mcpState;}
        if(command==='mcp_plan'){mcpState={...mcpState,operations:mcpState.operations.map(o=>o.id===args.id?{...o,status:args.approve?'approved':'rejected'}:o)};return mcpState;}
        if(command==='mcp_configuration')return {json:'{"mcpServers":{"kubo":{"command":"/fixture/Kubo","args":[]}}}',toml:'[mcp_servers.kubo]\ncommand="/fixture/Kubo"'};
        if(command==='mcp_proposal'){const p=mcpState.proposals.find(p=>p.id===args.id);if(!p)throw new Error('Fixture proposal missing');const result={...p,status:args.open?'opened':'discarded'};mcpState={...mcpState,proposals:mcpState.proposals.map(p=>p.id===args.id?result:p)};return result;}

        if (command === 'mysql_connect') { const input = args.input as Record<string, unknown>; return { ...input, password: undefined, id: 'mysql-fx', database: 'fixture_db', product: 'MariaDB', version: 'fixture' }; }
        if (command in answers) return answers[command];
        if (command.endsWith('_disconnect') || command.endsWith('_cancel')) return null;
        unknown.add(command);
        return null;
      },
    };
    Object.assign(window, { isTauri: true, __TAURI_INTERNALS__: bridge, __calls: calls, __unknown: unknown });
  }, options);
}

export async function goto(page: Page, section: Section) {
  await page.goto('/');
  await page.getByRole('navigation').getByRole('button', { name: section, exact: true }).click();
}
