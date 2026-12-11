import {test} from 'node:test';
import assert from 'node:assert/strict';
import {mkdtemp,writeFile,rm} from 'node:fs/promises';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {createHash} from 'node:crypto';
import {bundle,buildCommit} from '../publish-packages.mjs';

test('recovery distinguishes the installer commit from the publishing workflow commit',()=>{
 const source='a'.repeat(40),publisher='b'.repeat(40);
 assert.equal(buildCommit({GITHUB_SHA:publisher}),publisher);
 assert.equal(buildCommit({GITHUB_SHA:publisher,KUBO_BUILD_COMMIT:source}),source);
 assert.throws(()=>buildCommit({GITHUB_SHA:publisher,KUBO_BUILD_COMMIT:'main'}));
});

test('registry bundle requires all three exact installers, checksums and commit identities',async()=>{
 const dir=await mkdtemp(join(tmpdir(),'kubo-bundle-test-'));
 const version='0.3.0-alpha.3',commit='a'.repeat(40);
 const names=['aarch64.dmg','amd64.deb','x64-setup.exe'].map(s=>`Kubo_${version}_${s}`);
 const rows=names.map((n,i)=>`${createHash('sha256').update(`installer ${i}`).digest('hex')}  ${n}`);
 const sums=rows.join('\n')+'\n';
 try{
  for(const [i,name] of names.entries())await writeFile(join(dir,name),`installer ${i}`);
  await writeFile(join(dir,'SHA256SUMS.txt'),sums);
  for(const name of ['BUILD.json','BUILD-windows.json'])await writeFile(join(dir,name),JSON.stringify({version,commit}));
  assert.equal((await bundle(dir,version,commit)).size,6);
  await assert.rejects(bundle(dir,'0.3.0-alpha.4',commit),/version mismatch/);
  await assert.rejects(bundle(dir,version,'b'.repeat(40)),/commit mismatch/);
  await writeFile(join(dir,'SHA256SUMS.txt'),sums+rows[0]+'\n');
  await assert.rejects(bundle(dir,version,commit),/Duplicate/);
  await writeFile(join(dir,'SHA256SUMS.txt'),sums.replace(names[0],'../private.dmg'));
  await assert.rejects(bundle(dir,version,commit),/Malformed/);
  await writeFile(join(dir,'SHA256SUMS.txt'),sums);
  await writeFile(join(dir,names[0]),'corrupted');
  await assert.rejects(bundle(dir,version,commit),/checksum mismatch/);
 }finally{await rm(dir,{recursive:true,force:true});}
});
