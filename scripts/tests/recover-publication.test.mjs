import {test} from 'node:test';
import assert from 'node:assert/strict';
import {verifyRecovery,BUILD_JOBS} from '../recover-publication.mjs';
const commit='a'.repeat(40),version='0.3.0-alpha.3';
const run=()=>({workflowName:'Prepare installers',headSha:commit,status:'completed',conclusion:'failure',jobs:[...BUILD_JOBS.map(name=>({name,conclusion:'success'})),{name:'draft',conclusion:'failure'}]});
const release=()=>({isDraft:true,targetCommitish:commit,tagName:`v${version}`});
test('recovery preserves the exact accepted build and unpublished release identity',()=>{
 verifyRecovery({run:run(),release:release(),commit,version});
 for(const change of [r=>{r.headSha='b'.repeat(40);},r=>{r.status='in_progress';},r=>{r.jobs[0].conclusion='failure';},r=>{r.jobs.pop();r.jobs.pop();},r=>{r.workflowName='Another workflow';},r=>{r.jobs.push({name:'another build',conclusion:'failure'});}]){
  const value=run();change(value);assert.throws(()=>verifyRecovery({run:value,release:release(),commit,version}));
 }
 for(const change of [r=>{r.isDraft=false;},r=>{r.targetCommitish='b'.repeat(40);},r=>{r.tagName='v0.3.0-alpha.4';}]){
  const value=release();change(value);assert.throws(()=>verifyRecovery({run:run(),release:value,commit,version}));
 }
});
