// Real Tauri/WebKit first-run acceptance in a disposable app-data directory.
import {spawn} from 'node:child_process';import {mkdtemp,mkdir,writeFile} from 'node:fs/promises';import {tmpdir} from 'node:os';import {join,resolve} from 'node:path';import assert from 'node:assert/strict';import {setTimeout} from 'node:timers/promises';
import {cleanupNativeSmoke} from './native-smoke-cleanup.mjs';
const scratch=await mkdtemp(join(tmpdir(),'kubo-native-installer-'));
const driver=spawn('tauri-driver',['--port','4444'],{stdio:'inherit',env:{...process.env,XDG_DATA_HOME:join(scratch,'data'),XDG_CONFIG_HOME:join(scratch,'config'),TAURI_WEBVIEW_AUTOMATION:'true'}});
const base='http://127.0.0.1:4444';let session;
async function request(path,body,method='POST'){const response=await fetch(base+path,{method,headers:{'Content-Type':'application/json'},...(body?{body:JSON.stringify(body)}:{}),signal:AbortSignal.timeout(path==='/session'?60000:15000)});const data=await response.json();if(!response.ok||data.value?.error)throw new Error(JSON.stringify(data));return data.value;}
async function execute(script,args=[]){return request(`/session/${session}/execute/sync`,{script,args});}
async function until(script,timeout=30000){const deadline=Date.now()+timeout;while(Date.now()<deadline){if(await execute(script))return;await setTimeout(300);}throw new Error(`Native condition timed out: ${script}\n${await execute('return document.body.innerText')}`);}
try{
 for(let i=0;i<60;i++){try{await request('/status',undefined,'GET');break;}catch{if(i===59)throw new Error('Native driver did not start');await setTimeout(500);}}
 const value=await request('/session',{capabilities:{alwaysMatch:{'tauri:options':{application:resolve(process.env.KUBO_SMOKE_BINARY||'src-tauri/target/debug/kubo')}}}});session=value.sessionId;
 await until('return !!document.querySelector("dialog[open]")');
 assert.match(await execute('return document.body.innerText'),/Preparar entorno local/);
 assert.equal(await execute('return [...document.querySelectorAll("button")].find(b=>b.textContent==="Instalar y arrancar selección").disabled'),true);
 await execute('const cards=[...document.querySelectorAll(".installer-package")]; if(cards.length!==3)throw new Error("Expected bundled Web/MySQL/PG"); for(const card of cards){const box=card.querySelector("input[type=checkbox]");if(!box.checked)box.click();} const input=document.querySelector(".installer-password input");const setter=Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,"value").set;setter.call(input,"Kubo-disposable-UI-test-8472");input.dispatchEvent(new Event("input",{bubbles:true}));document.querySelector(".installer-consent input").click();');
 await until('return ![...document.querySelectorAll("button")].find(b=>b.textContent==="Instalar y arrancar selección").disabled');
 await execute('[...document.querySelectorAll("button")].find(b=>b.textContent==="Instalar y arrancar selección").click()');
 await until('return [...document.querySelectorAll("button")].some(b=>b.textContent==="Ver servicios")',240000);
 assert.ok(!(await execute('return document.body.innerText')).includes('Instalación con errores'));
 await execute('[...document.querySelectorAll("button")].find(b=>b.textContent==="Ver servicios").click()');
 await until('return document.querySelectorAll(".owned-services article").length===3 || document.querySelectorAll(".owned-service").length===3');
 const text=await execute('return document.querySelector(".owned-services").innerText');for(const name of ['Apache/PHP','MySQL','PostgreSQL'])assert.ok(text.includes(name),text);
 await mkdir('test-results',{recursive:true});await writeFile('test-results/native-installer-linux.png',Buffer.from(await request(`/session/${session}/screenshot`,undefined,'GET'),'base64'));
 await execute('[...document.querySelectorAll("button")].find(b=>b.textContent==="Detener propios").click()');await until('return [...document.querySelectorAll("button")].some(b=>b.textContent==="Confirmar parada")');await execute('[...document.querySelectorAll("button")].find(b=>b.textContent==="Confirmar parada").click()');
 await until('return !document.querySelector("dialog[open]") && [...document.querySelectorAll(".owned-card [role=status]")].filter(s=>s.textContent.includes("Detenido")).length===3',30000);
 console.log('Native Linux first-run installer: real bundled Web/MySQL/PG installed, displayed and stopped.');
}finally{if(session)await request(`/session/${session}`,undefined,'DELETE').catch(()=>{});await cleanupNativeSmoke({driver,scratch});}
