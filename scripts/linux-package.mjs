// Contributor/CI helpers only. Runtime installation never invokes these tools.
import {spawn} from 'node:child_process';
import {createHash} from 'node:crypto';
import {copyFile,mkdir,open,readFile,readdir,writeFile} from 'node:fs/promises';
import {basename,join,posix} from 'node:path';
export async function run(program,args,cwd,env={}) {
 return await new Promise((ok,bad)=>{let output='';const child=spawn(program,args,{cwd,env:{...process.env,...env},stdio:['ignore','pipe','pipe']});child.stdout.on('data',b=>output+=b);child.stderr.on('data',b=>output+=b);child.once('error',bad);child.once('exit',code=>code===0?ok(output):bad(new Error(`${program} ${args.join(' ')} failed (${code})\n${output.slice(-12000)}`)));});
}
export const digest=bytes=>createHash('sha256').update(bytes).digest('hex');
export function systemAbi(name){return /^(ld-linux.*|lib(c|m|dl|pthread|rt|resolv|util|anl|nss_[^.]+)\.so\..*)$/.test(name);}
export function dependencies(output){return output.split('\n').flatMap(line=>{if(line.includes('=> not found')||/version .+ not found/.test(line))throw new Error(`Unresolved library: ${line.trim()}`);const m=line.match(/^\s*(\S+) => (\/\S+) \(/);return m?[[m[1],m[2]]]:[];});}
export function relativeRpath(root,file,rpath){
 const {join,relative,resolve,dirname}=posix;
 const paths=[join(root,'runtime/lib'),join(root,'lib'),join(root,'lib/private')];
 for(const item of rpath.split(':')){const p=item.replaceAll('${ORIGIN}','$ORIGIN');if(p.startsWith(root+'/'))paths.push(p);else if(p.startsWith('$ORIGIN')){const resolved=resolve(dirname(file),p.slice(7).replace(/^\//,''));if(resolved===root||resolved.startsWith(root+'/'))paths.push(resolved);}}
 return [...new Set(paths.map(p=>'$ORIGIN/'+relative(dirname(file),p)))].join(':');
}
async function files(root){const out=[];for(const d of await readdir(root,{withFileTypes:true})){const p=join(root,d.name);if(d.isDirectory())out.push(...await files(p));else if(d.isFile())out.push(p);}return out;}
async function elf(path){const f=await open(path);try{const b=Buffer.alloc(4);await f.read(b,0,4,0);return b.equals(Buffer.from([127,69,76,70]));}finally{await f.close();}}
export async function relocate(root){
 const libs=join(root,'runtime/lib');await mkdir(libs,{recursive:true});
 const originals=[];for(const file of await files(root))if(await elf(file))originals.push(file);
 const queue=[...originals],copied=new Map(),notices=new Set();
 for(let i=0;i<queue.length;i++){
  let output;try{output=await run('/usr/bin/ldd',[queue[i]]);}catch(e){if(/not a dynamic executable|statically linked/.test(String(e)))continue;throw e;}
  for(const [name,path]of dependencies(output)){
   if(systemAbi(name)||path.startsWith(root+'/'))continue;
   const hash=digest(await readFile(path));if(copied.has(name)){if(copied.get(name)!==hash)throw new Error(`Conflicting SONAME ${name}`);continue;}
   copied.set(name,hash);const dest=join(libs,name);await copyFile(path,dest);queue.push(dest);
   let owner;try{owner=(await run('/usr/bin/dpkg-query',['-S',path])).split(': ')[0].split(':')[0];}catch{try{owner=(await run('/usr/bin/dpkg-query',['-S','*/'+basename(path)])).split(': ')[0].split(':')[0];}catch{throw new Error(`No package/license owner for ${path}`);}}
   if(!notices.has(owner)){notices.add(owner);const target=join(root,'licenses',owner);await mkdir(target,{recursive:true});await copyFile(join('/usr/share/doc',owner,'copyright'),join(target,'copyright'));await writeFile(join(target,'package.txt'),await run('/usr/bin/dpkg-query',['-W','-f=${binary:Package}\t${Version}\t${source:Package}\n',owner]));}
  }
 }
 // Every executable and library resolves its private non-glibc libraries without LD_LIBRARY_PATH.
 for(const file of new Set([...originals,...queue.filter(p=>p.startsWith(libs+'/'))])){
  let rpath;try{rpath=(await run('/usr/bin/patchelf',['--print-rpath',file])).trim();}catch{continue;}
  await run('/usr/bin/patchelf',['--force-rpath','--set-rpath',relativeRpath(root,file,rpath),file]);
 }
 for(const file of originals){let output;try{output=await run('/usr/bin/ldd',[file]);}catch(e){if(/not a dynamic executable|statically linked/.test(String(e)))continue;throw e;}for(const[name,path]of dependencies(output))if(!systemAbi(name)&&!path.startsWith(root+'/'))throw new Error(`Nonportable dependency ${file}: ${path}`);}
 await mkdir(join(root,'licenses'),{recursive:true});await writeFile(join(root,'licenses/system-libraries.json'),JSON.stringify({baseline:'Ubuntu22.04 glibc2.35 x86_64',libraries:[...copied].map(([name,sha256])=>({name,sha256})),sources:'https://archive.ubuntu.com/ubuntu/ ; https://security.ubuntu.com/ubuntu/'},null,2));
 console.log(`Relocated ${originals.length} ELF files with ${copied.size} private libraries.`);
}
