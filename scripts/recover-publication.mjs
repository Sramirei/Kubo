// Finish publication without rebuilding or relabelling previously accepted installers.
import assert from 'node:assert/strict';
import {execFileSync} from 'node:child_process';
import {mkdir,readFile,writeFile} from 'node:fs/promises';
import {pathToFileURL} from 'node:url';
import {bundle} from './publish-packages.mjs';
import {verifyIdentity} from './release-identity.mjs';

export const BUILD_JOBS=['windows / windows','checks / native-macos-intel','checks / web-checks','checks / native-linux-x64','linux / linux','checks / native-macos-arm64','linux / clean-install (ubuntu-22.04)','linux / clean-install (ubuntu-24.04)','macos'];
export function verifyRecovery({run,release,commit,version}){
 assert.match(commit,/^[a-f0-9]{40}$/);assert.match(version,/^\d+\.\d+\.\d+-alpha\.\d+$/);
 assert.equal(run.workflowName,'Prepare installers');assert.equal(run.headSha,commit);
 assert.equal(run.status,'completed');assert.ok(['success','failure'].includes(run.conclusion));
 assert.ok(run.jobs.every(job=>job.name==='draft'||job.conclusion==='success'),'Another acceptance job did not pass');
 for(const name of BUILD_JOBS){
  const matches=run.jobs.filter(job=>job.name===name);
  assert.equal(matches.length,1,`Missing or duplicate acceptance job: ${name}`);
  assert.equal(matches[0].conclusion,'success',`Acceptance did not pass: ${name}`);
 }
 verifyIdentity(commit,release,null);assert.equal(release.tagName,`v${version}`);
}
async function recover(){
 const {SOURCE_RUN:runId,SOURCE_COMMIT:commit,GITHUB_REPOSITORY:repo}=process.env;
 assert.match(runId??'',/^[1-9][0-9]*$/);assert.match(commit??'',/^[a-f0-9]{40}$/);
 assert.equal(repo,'Sramirei/Kubo');
 const gh=args=>execFileSync('gh',args,{encoding:'utf8',maxBuffer:8*1024*1024}).trim();
 const git=args=>execFileSync('git',args,{encoding:'utf8'}).trim();
 const {version}=JSON.parse(await readFile('package.json','utf8')),tag=`v${version}`;
 const run=JSON.parse(gh(['run','view',runId,'--repo',repo,'--json','workflowName,headSha,status,conclusion,jobs,event,url']));
 assert.ok(['workflow_dispatch','push'].includes(run.event));
 const release=JSON.parse(gh(['release','view',tag,'--repo',repo,'--json','isDraft,targetCommitish,tagName']));
 verifyRecovery({run,release,commit,version});
 git(['merge-base','--is-ancestor',commit,'origin/main']);
 assert.equal(JSON.parse(git(['show',`${commit}:package.json`])).version,version);
 const refs=git(['ls-remote','--tags','origin',`refs/tags/${tag}`,`refs/tags/${tag}^{}`]).split('\n').filter(Boolean);
 if(refs.length){const row=refs.find(r=>r.endsWith('^{}'))??refs[0];assert.equal(row.split(/\s+/)[0],commit,'Tag belongs to another commit');}
 if(process.argv.includes('--publish')){
  await bundle('dist-release',version,commit);
  const pkg=JSON.parse(await readFile('dist-release/PACKAGES.json','utf8'));
  assert.equal(pkg.commit,commit);assert.equal(pkg.version,version);
  assert.match(pkg.immutable,/^ghcr\.io\/sramirei\/kubo-installers@sha256:[a-f0-9]{64}$/);
  gh(['release','upload',tag,'dist-release/PACKAGES.json','dist-release/RECOVERY.json','--repo',repo,'--clobber']);
  gh(['release','edit',tag,'--repo',repo,'--draft=false','--prerelease']);
  console.log(`Published accepted build ${commit}`);return;
 }
 await mkdir('dist-release',{recursive:true});
 for(const name of [`Kubo_${version}_aarch64.dmg`,`Kubo_${version}_amd64.deb`,`Kubo_${version}_x64-setup.exe`,'SHA256SUMS.txt','BUILD.json','BUILD-windows.json'])
  gh(['release','download',tag,'--repo',repo,'--dir','dist-release','--pattern',name]);
 await bundle('dist-release',version,commit);
 await writeFile('dist-release/RECOVERY.json',JSON.stringify({version,commit,sourceRun:run.url,publicationCommit:process.env.GITHUB_SHA,publicationRun:`https://github.com/${repo}/actions/runs/${process.env.GITHUB_RUN_ID}`},null,2)+'\n');
 console.log(`Verified existing draft and all nine acceptance jobs for ${commit}`);
}
if(process.argv[1]&&import.meta.url===pathToFileURL(process.argv[1]).href)await recover();
