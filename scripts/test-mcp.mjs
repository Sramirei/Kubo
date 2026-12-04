// Independent stdio client. Uses an explicitly authorized client of the running
// Kubo app; never reads agent configs, tokens, databases or provider accounts.
import {spawn} from 'node:child_process';
import {createInterface} from 'node:readline';
import {resolve} from 'node:path';
import assert from 'node:assert/strict';
const options=process.argv.slice(2);
if(options.includes('--help')){console.log('node scripts/test-mcp.mjs --client <ID exportado por Kubo> [--binary /ruta/Kubo] [--modern]\nActiva MCP y autoriza un cliente en la app antes de ejecutar. No inicia turnos de IA ni ejecuta SQL.');process.exit(0);}
const option=name=>{const i=options.indexOf(name);return i<0?undefined:options[i+1];};
const id=option('--client');
if(!id||!/^[0-9a-f]{32}$/.test(id))throw new Error('Proporciona --client con el ID de la configuración exportada por Kubo; no es un token.');
const binary=resolve(option('--binary')??'src-tauri/target/debug/kubo');
const modern=options.includes('--modern');
const timeoutMs=Math.min(120000,Math.max(1000,Number(process.env.KUBO_MCP_SMOKE_TIMEOUT_MS)||20000));
const child=spawn(binary,['--mcp-stdio','--client',id],{stdio:['pipe','pipe','pipe']});
const pending=new Map();let sequence=0;let stderr='';
child.stderr.on('data',data=>{stderr=(stderr+data.toString()).slice(-2048);});
function fail(error){for(const item of pending.values()){clearTimeout(item.timer);item.reject(error);}pending.clear();}
child.once('error',error=>fail(error));
const exited=new Promise(resolve=>child.once('exit',code=>{fail(new Error(`El puente terminó (${code}). ${stderr}`));resolve(code);}));
const lines=createInterface({input:child.stdout});
lines.on('line',line=>{let value;try{value=JSON.parse(line);}catch{fail(new Error('Stdout contiene algo que no es MCP JSON.'));return;}const item=pending.get(value.id);if(item){pending.delete(value.id);clearTimeout(item.timer);item.resolve(value);}});
const meta=modern?{'io.modelcontextprotocol/protocolVersion':'2026-07-28','io.modelcontextprotocol/clientInfo':{name:'kubo-independent-smoke',version:'1'},'io.modelcontextprotocol/clientCapabilities':{}}:undefined;
function request(method,params={}){const id=++sequence;return new Promise((resolve,reject)=>{const timer=setTimeout(()=>{pending.delete(id);reject(new Error(`Tiempo máximo: ${method}. ${stderr}`));},timeoutMs);pending.set(id,{resolve,reject,timer});child.stdin.write(JSON.stringify({jsonrpc:'2.0',id,method,params:{...params,...(meta?{_meta:meta}:{})}})+'\n');});}
try{
 if(!modern){const initialized=await request('initialize',{protocolVersion:'2025-11-25',capabilities:{},clientInfo:{name:'kubo-independent-smoke',version:'1'}});assert.ok(initialized.result,JSON.stringify(initialized));assert.equal(initialized.result.protocolVersion,'2025-11-25');child.stdin.write(JSON.stringify({jsonrpc:'2.0',method:'notifications/initialized'})+'\n');}
 const tools=await request('tools/list');assert.equal(tools.result.tools.length,7);
 const result=await request('tools/call',{name:'kubo_status',arguments:{}});assert.ok(!result.result.isError,JSON.stringify(result));const status=JSON.parse(result.result.content[0].text);assert.equal(status.available,true);assert.equal(status.writes,false);
 const denied=await request('tools/call',{name:'kubo_schema',arguments:{resourceId:'not-a-granted-resource'}});assert.equal(denied.result.isError,true);
 console.log(JSON.stringify({protocol:modern?'2026-07-28':'2025-11-25',toolCount:7,connected:true,arbitraryResourceDenied:true,writes:false}));
 child.stdin.end();let timer;const exit=await Promise.race([exited,new Promise((_,reject)=>{timer=setTimeout(()=>reject(new Error('El puente no terminó al cerrar stdin.')),5000);})]).finally(()=>clearTimeout(timer));assert.equal(exit,0);
}finally{lines.close();fail(new Error('Smoke terminado.'));if(child.exitCode===null)child.kill('SIGTERM');}
