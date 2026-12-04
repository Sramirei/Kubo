import {readdir,readFile,writeFile} from 'node:fs/promises';import {join} from 'node:path';import {createHash} from 'node:crypto';import assert from 'node:assert/strict';
const root=process.argv[2]||'dist-release',entries=await readdir(root),checks=entries.filter(n=>/^SHA256SUMS-[a-z0-9-]+\.txt$/.test(n)),seen=new Set(),rows=[];
assert.equal(checks.length,2,'Expected Linux and macOS checksum manifests');
for(const name of checks){for(const row of (await readFile(join(root,name),'utf8')).trim().split('\n')){const m=row.match(/^([a-f0-9]{64}) {2}([a-zA-Z0-9_.-]+)$/);assert.ok(m,'Malformed checksum row');assert.ok(!seen.has(m[2]),'Duplicate asset');seen.add(m[2]);const bytes=await readFile(join(root,m[2]));assert.equal(createHash('sha256').update(bytes).digest('hex'),m[1],`Corrupt asset ${m[2]}`);rows.push(row);}}
assert.ok([...seen].some(n=>/_aarch64\.dmg$/.test(n))&&[...seen].some(n=>/_amd64\.deb$/.test(n)),'Release architectures mismatch');
assert.equal(seen.size,2,'Exactly one DMG and one DEB required');assert.equal([...seen].filter(n=>n.endsWith('.dmg')).length,1);assert.equal([...seen].filter(n=>n.endsWith('.deb')).length,1);
const version=JSON.parse(await readFile('package.json','utf8')).version;assert.ok([...seen].every(n=>n.includes(version)),'Asset version mismatch');
await writeFile(join(root,'SHA256SUMS.txt'),rows.sort().join('\n')+'\n');await writeFile(join(root,'BUILD.json'),JSON.stringify({version,commit:process.env.GITHUB_SHA,run:`https://github.com/${process.env.GITHUB_REPOSITORY}/actions/runs/${process.env.GITHUB_RUN_ID}`,platforms:['macOS Apple Silicon 15+','Ubuntu 22.04/24.04 x86_64'],prerelease:true},null,2)+'\n');
console.log('Verified exact prerelease assets and checksums.');
