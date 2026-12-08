import {test} from 'node:test';
import assert from 'node:assert/strict';
import {mkdtemp,writeFile,rm} from 'node:fs/promises';
import {join,resolve} from 'node:path';
import {tmpdir} from 'node:os';
import {execFile} from 'node:child_process';
import {promisify} from 'node:util';
const exec=promisify(execFile);
const names=['kubo_status','kubo_environment','kubo_resources','kubo_schema','kubo_domain_status','kubo_propose_sql','kubo_proposal_status','kubo_project_inspect','kubo_plan_environment','kubo_apply_plan','kubo_operation_status','kubo_project_stop'];

test('independent smoke requires M2 tools and checks ungranted environment calls in both protocols', {skip:process.platform==='win32'?'Executable stdio fixture requires Unix; the native Windows bridge is unsupported':false},async()=>{
 const dir=await mkdtemp(join(tmpdir(),'kubo-mcp-client-'));
 const binary=join(dir,'fixture');
 const run=modern=>exec(process.execPath,[resolve('scripts/test-mcp.mjs'),'--binary',binary,'--client','a'.repeat(32),...(modern?['--modern']:[])],{timeout:10000});
 const fixture=tools=>`#!/usr/bin/env node
import {createInterface} from 'node:readline';
const tools=${JSON.stringify(tools)};
createInterface({input:process.stdin}).on('line',line=>{
 const request=JSON.parse(line);if(!request.id)return;
 const result=request.method==='initialize'?{protocolVersion:'2025-11-25'}:
 request.method==='tools/list'?{tools:tools.map(name=>({name}))}:
 request.params.name==='kubo_status'?{content:[{type:'text',text:JSON.stringify({available:true,writes:false})}]}:
 {isError:true,content:[{type:'text',text:'Denied'}]};
 console.log(JSON.stringify({jsonrpc:'2.0',id:request.id,result}));
});
`;
 try{
  await writeFile(binary,fixture(names.slice(0,7)),{mode:0o700});
  await assert.rejects(run(false),/AssertionError/);
  await writeFile(binary,fixture(names));
  for(const modern of [false,true]){
   const {stdout}=await run(modern);const report=JSON.parse(stdout);
   assert.equal(report.toolCount,12);assert.equal(report.environmentOperationsDenied,true);
   assert.equal(report.arbitraryResourceDenied,true);
  }
 }finally{await rm(dir,{recursive:true,force:true});}
});
