// Native installers stored as OCI artifacts, not a runnable container image.
import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {readFile,writeFile,mkdtemp,rm} from 'node:fs/promises';
import {join,resolve} from 'node:path';
import {tmpdir} from 'node:os';
import {spawnSync} from 'node:child_process';
import {pathToFileURL} from 'node:url';

const digest=bytes=>createHash('sha256').update(bytes).digest('hex');
export function buildCommit(env){
 const commit=env.KUBO_BUILD_COMMIT??env.GITHUB_SHA;
 assert.match(commit??'',/^[a-f0-9]{40}$/,'An immutable build commit is required');
 return commit;
}
export async function bundle(root,version,commit){
 assert.match(version,/^\d+\.\d+\.\d+-alpha\.\d+$/);
 assert.match(commit,/^[a-f0-9]{40}$/);
 const manifest=await readFile(join(root,'SHA256SUMS.txt'),'utf8');
 const files=new Map();
 for(const line of manifest.trim().split('\n')){
  const row=line.match(/^([a-f0-9]{64}) {2}([a-zA-Z0-9_.-]+)$/);
  assert.ok(row,'Malformed checksum row');
  assert.ok(!files.has(row[2]),'Duplicate installer');
  assert.ok(row[2].includes(`_${version}_`),'Installer version mismatch');
  const bytes=await readFile(join(root,row[2]));
  assert.equal(digest(bytes),row[1],'Installer checksum mismatch');
  files.set(row[2],row[1]);
 }
 assert.equal(files.size,3,'Exactly three installers required');
 for(const suffix of ['_aarch64.dmg','_amd64.deb','_x64-setup.exe'])
  assert.equal([...files.keys()].filter(n=>n.endsWith(suffix)).length,1,'Installer platform mismatch');
 for(const name of ['BUILD.json','BUILD-windows.json']){
  const bytes=await readFile(join(root,name));
  const metadata=JSON.parse(bytes.toString().replace(/^\uFEFF/,''));
  assert.equal(metadata.version,version,'Build version mismatch');
  assert.equal(metadata.commit,commit,'Build commit mismatch');
  files.set(name,digest(bytes));
 }
 files.set('SHA256SUMS.txt',digest(Buffer.from(manifest)));
 return files;
}

async function publish(){
 const commit=buildCommit(process.env);
 const {GITHUB_REPOSITORY:repo,GH_TOKEN:token,GITHUB_ACTOR:actor}=process.env;
 assert.match(repo??'',/^[A-Za-z0-9_.-]+\/[A-Za-z0-9_.-]+$/);
 assert.ok(token&&actor,'Actions registry credentials required');
 const {version}=JSON.parse(await readFile('package.json','utf8'));
 const root=resolve('dist-release'),files=await bundle(root,version,commit);
 const reference=`ghcr.io/${repo.toLowerCase()}-installers:${version}`;
 const run=(args,options={})=>{
  const result=spawnSync('oras',args,{cwd:root,encoding:'utf8',maxBuffer:4*1024*1024,...options});
  if(result.error)throw result.error;
  assert.equal(result.status,0,`ORAS ${args[0]} failed: ${result.stderr}`);
  return result.stdout.trim();
 };
 run(['login','ghcr.io','--username',actor,'--password-stdin'],{input:token});
 try{
  const prior=spawnSync('oras',['manifest','fetch',reference],{encoding:'utf8'});
  if(prior.status===0){
   const old=JSON.parse(prior.stdout);
   assert.equal(old.annotations?.['org.opencontainers.image.revision'],commit,'Package tag belongs to another commit');
   const layers=new Map(old.layers.map(l=>[l.annotations?.['org.opencontainers.image.title'],l.digest]));
   assert.equal(layers.size,files.size,'Existing package has different files');
   for(const [name,hash] of files)assert.equal(layers.get(name),`sha256:${hash}`,'Existing package differs');
  }else{
   assert.match(prior.stderr??'',/MANIFEST_UNKNOWN|not found|404/i,'Cannot establish whether package tag exists');
   run(['push','--artifact-type','application/vnd.kubo.installers.v1',
    '--annotation',`org.opencontainers.image.source=https://github.com/${repo}`,
    '--annotation',`org.opencontainers.image.revision=${commit}`,
    '--annotation',`org.opencontainers.image.version=${version}`,
    '--annotation','org.opencontainers.image.description=Instaladores nativos de Kubo para macOS, Linux y Windows',
    reference,...[...files.keys()].map(name=>`${name}:application/octet-stream`)]);
  }
  const resolved=run(['resolve',reference]);
  assert.match(resolved,/^sha256:[a-f0-9]{64}$/);
  const immutable=`${reference.split(':')[0]}@${resolved}`;
  const temp=await mkdtemp(join(tmpdir(),'kubo-package-'));
  try{
   run(['pull',immutable,'--output',temp]);
   for(const [name,hash] of files)assert.equal(digest(await readFile(join(temp,name))),hash,'Registry roundtrip mismatch');
  }finally{await rm(temp,{recursive:true,force:true});}
  await writeFile(join(root,'PACKAGES.json'),JSON.stringify({reference,immutable,version,commit,files:Object.fromEntries(files)},null,2)+'\n');
  console.log(`Verified GitHub Packages: ${immutable}`);
 }finally{run(['logout','ghcr.io']);}
}
if(process.argv[1]&&import.meta.url===pathToFileURL(process.argv[1]).href)await publish();
