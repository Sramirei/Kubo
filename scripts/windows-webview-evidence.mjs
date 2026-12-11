// Read-only CDP evidence from the disposable Windows app, never a user's browser.
import {writeFile,mkdir} from 'node:fs/promises';
import assert from 'node:assert/strict';
import {pathToFileURL} from 'node:url';
export function localDebugger(value,port){
 const url=new URL(value);
 assert.equal(url.protocol,'ws:');assert.ok(['127.0.0.1','localhost'].includes(url.hostname));
 assert.equal(url.port,String(port));assert.ok(url.pathname.startsWith('/devtools/page/'));
 return url.href;
}
async function inspect(){
 const port=Number(process.argv[2]),prefix=process.argv[3];
 assert.ok(Number.isInteger(port)&&port>=1024&&port<=65535);
 assert.match(prefix??'',/^test-results\/windows-[a-z-]+$/);
 const report={events:[]};let socket;
 try{
  const response=await fetch(`http://127.0.0.1:${port}/json/list`,{signal:AbortSignal.timeout(5000)});
  assert.equal(response.status,200);const targets=await response.json();
  report.targets=targets.map(({id,title,type,url})=>({id,title,type,url}));
  const pages=targets.filter(t=>t.type==='page');
  const target=pages.find(t=>/^(?:https?:\/\/tauri\.localhost|tauri:\/\/localhost)(?:\/|$)/.test(t.url))
   ??(pages.length===1&&pages[0].url==='about:blank'?pages[0]:null);
  assert.ok(target,'No Kubo document target');
  socket=new WebSocket(localDebugger(target.webSocketDebuggerUrl,port));
  await new Promise((resolve,reject)=>{const timer=setTimeout(()=>reject(new Error('Debugger connection timeout')),5000);socket.addEventListener('open',()=>{clearTimeout(timer);resolve();},{once:true});socket.addEventListener('error',()=>{clearTimeout(timer);reject(new Error('Debugger connection failed'));},{once:true});});
  let id=0;const pending=new Map();
  socket.addEventListener('message',event=>{const value=JSON.parse(event.data);if(value.id){const item=pending.get(value.id);if(item){clearTimeout(item.timer);pending.delete(value.id);if(value.error)item.reject(new Error(JSON.stringify(value.error)));else item.resolve(value.result);}}else if(report.events.length<100)report.events.push(value);});
  const send=(method,params={})=>new Promise((resolve,reject)=>{const next=++id;const timer=setTimeout(()=>{pending.delete(next);reject(new Error(`Debugger timeout: ${method}`));},5000);pending.set(next,{resolve,reject,timer});socket.send(JSON.stringify({id:next,method,params}));});
  await send('Log.enable');await send('Runtime.enable');
  report.page=await send('Runtime.evaluate',{expression:`JSON.stringify({url:location.href,title:document.title,ready:document.readyState,text:document.body?.innerText.slice(0,20000),html:document.documentElement.outerHTML.slice(0,50000),agent:navigator.userAgent,secure:isSecureContext,tauri:!!window.__TAURI_INTERNALS__,resources:performance.getEntriesByType('resource').slice(0,100).map(r=>({name:r.name,duration:r.duration,transferSize:r.transferSize}))})`,returnByValue:true});
  try{const shot=await send('Page.captureScreenshot',{format:'png'});await writeFile(`${prefix}-webview.png`,Buffer.from(shot.data,'base64'));}catch(error){report.screenshotError=error.message;}
 }catch(error){report.error=error.message;}
 finally{socket?.close();await mkdir('test-results',{recursive:true});await writeFile(`${prefix}-webview.json`,JSON.stringify(report,null,2)+'\n');}
}
if(process.argv[1]&&import.meta.url===pathToFileURL(process.argv[1]).href)await inspect();
