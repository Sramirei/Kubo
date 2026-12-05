import {readdir,readFile,writeFile} from 'node:fs/promises';import {join} from 'node:path';import {createHash} from 'node:crypto';import assert from 'node:assert/strict';
const root=process.argv[2]||'dist-release',entries=await readdir(root),checks=entries.filter(n=>/^SHA256SUMS-[a-z0-9-]+\.txt$/.test(n)),seen=new Set(),rows=[];
assert.equal(checks.length,3,'Expected Linux, macOS and Windows checksum manifests');
for(const name of checks){for(const row of (await readFile(join(root,name),'utf8')).trim().split('\n')){const m=row.match(/^([a-f0-9]{64}) {2}([a-zA-Z0-9_.-]+)$/);assert.ok(m,'Malformed checksum row');assert.ok(!seen.has(m[2]),'Duplicate asset');seen.add(m[2]);const bytes=await readFile(join(root,m[2]));assert.equal(createHash('sha256').update(bytes).digest('hex'),m[1],`Corrupt asset ${m[2]}`);rows.push(row);}}
for(const pattern of [/_aarch64\.dmg$/,/_amd64\.deb$/,/_x64-setup\.exe$/])assert.equal([...seen].filter(n=>pattern.test(n)).length,1,'Release architectures mismatch');
assert.equal(seen.size,3,'Exactly one DMG, one DEB and one Windows installer required');
const version=JSON.parse(await readFile('package.json','utf8')).version;assert.ok([...seen].every(n=>n.includes(`_${version}_`)),'Asset version mismatch');
const windows=JSON.parse((await readFile(join(root,'BUILD-windows.json'),'utf8')).replace(/^\uFEFF/,''));assert.equal(windows.version,version,'Windows build version mismatch');assert.equal(windows.commit,process.env.GITHUB_SHA,'Windows installer belongs to another commit');
await writeFile(join(root,'SHA256SUMS.txt'),rows.sort().join('\n')+'\n');await writeFile(join(root,'BUILD.json'),JSON.stringify({version,commit:process.env.GITHUB_SHA,run:`https://github.com/${process.env.GITHUB_REPOSITORY}/actions/runs/${process.env.GITHUB_RUN_ID}`,platforms:['macOS Apple Silicon 15+','Ubuntu 22.04/24.04 x86_64','Windows x64 (vista previa)'],prerelease:true},null,2)+'\n');
console.log('Verified exact prerelease assets and checksums.');
