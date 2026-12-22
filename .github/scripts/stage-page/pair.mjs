// Only the scratch launcher receives this pair. Never write a release pin.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync, readdirSync, lstatSync } from 'node:fs';
import { registerHooks } from 'node:module';
import { dirname, join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

const engineTree='c9cd2e4cc7cb25368864bedbd15757cfe419413d';
const clientTree='df6de934d5baab6c04810d962c8ad30fdab6e323';
const kit={version:'2.47',protocol:2};
const kitHash='83ffb1c4c51b6d2a9bb6a183dcf0af4faf4d92308ecd77bec882c5535295b279';
const replica={
  'replica.js':'7b7947ffedcb4dc27ba5de0997d9a01adeb46f600a5a70f607779a88d5f086e4',
  'replica_bg.wasm':'26d3ef356b95780971bf81035b3ed9ecf01f909b6347aed6f1dcab34d8b20023',
};
const json=file=>JSON.parse(readFileSync(file,'utf8'));
const hash=file=>createHash('sha256').update(readFileSync(file)).digest('hex');
const git=(cwd,...args)=>execFileSync('git',args,{cwd,encoding:'utf8'}).trim();

export function verifyHeads(root,soul,engineCommit,clientCommit){
  for(const [repo,rev,tree] of [[root,engineCommit,engineTree],[soul,clientCommit,clientTree]]){
    assert.match(rev,/^[a-f0-9]{40}$/);
    assert.equal(git(repo,'rev-parse','HEAD'),rev);
    assert.equal(git(repo,'rev-parse','HEAD^{tree}'),tree);
    assert.equal(git(repo,'status','--porcelain','--untracked-files=no'),'');
  }
  const k=json(join(soul,'kit.pin.json'));
  assert.equal(k.version,kit.version);
  assert.equal(k.sha256,kitHash);
  return {engineCommit,clientCommit,engineTree,clientTree};
}

function files(dir,m){
  const names=m.files.map(f=>f.name);
  assert.equal(new Set(names).size,names.length);
  for(const name of ['soul.mjs','eden.mjs',...Object.keys(replica)])assert.ok(names.includes(name));
  assert.deepEqual(readdirSync(dir).filter(n=>!['release.json','soul-client.json'].includes(n)).sort(),names.sort());
  for(const f of m.files){
    assert.match(f.name,/^[a-zA-Z0-9._-]+$/);
    const file=join(dir,f.name),s=lstatSync(file);
    assert.ok(s.isFile());
    assert.equal(s.size,f.bytes);
    assert.equal(f.version,m.version);
    assert.equal(hash(file),f.sha256);
    if(Object.hasOwn(replica,f.name))assert.equal(f.sha256,replica[f.name]);
    if(['soul.mjs','eden.mjs'].includes(f.name)){
      assert.equal(f.sha256,m.sha256);
      assert.equal(f.bytes,m.bytes);
    }
  }
}

export function verifyPair(root,soul,engineCommit,clientCommit,release){
  const heads=verifyHeads(root,soul,engineCommit,clientCommit);
  const rel=json(release);
  assert.equal(rel.commit,clientCommit);
  assert.equal(rel.version,'0.6.36');
  assert.deepEqual(rel.kit,{...kit,sha256:kitHash});
  const base=dirname(resolve(release));
  const from=join(base,'soul-client-'+rel.version+'.tar');
  assert.equal(lstatSync(from).size,rel.bytes);
  assert.equal(hash(from),rel.sha256);
  const dir=join(base,'client'),m=json(join(dir,'soul-client.json'));
  assert.equal(m.commit,clientCommit);
  assert.equal(m.version,rel.version);
  assert.equal(m.sha256,rel.clientSha256);
  files(dir,m);
  const old=json(join(root,'v2/client/release.json'));
  assert.equal(old.version,'0.6.35');
  assert.equal(old.minVersion,'0.6.10');
  assert.equal(old.supported.length,22);
  const id=({version,sha256,bytes})=>({version,sha256,bytes});
  const pin={...old,...id(rel),kit,supported:[id(old),...old.supported]};
  assert.equal(new Set(pin.supported.map(r=>r.version)).size,pin.supported.length);
  const evidence={...heads,version:rel.version,clientHash:m.sha256,tarHash:rel.sha256,files:m.files.length,
    kit:rel.kit,minVersion:pin.minVersion,supported:pin.supported.length,mode:'rehearsal'};
  return {pin,from,m,evidence};
}

// The create-world route has no options parameter for pinnedClient.
// Supply the explicit full pin and local artifact via the existing API.
export function installPair(tools,{pin,from}){
  const mod=pathToFileURL(join(tools,'tools/playtest/arena/new-engine/old-page.mjs')).href;
  let seen=0;
  const hook=registerHooks({load(url,ctx,next){
    const res=next(url,ctx);
    if(url!==mod)return res;
    const src=Buffer.from(res.source).toString(),needle='await pinnedClient(client);';
    assert.equal(src.split(needle).length,2);
    const options=JSON.stringify({pin,from,candidate:null});
    ++seen;
    return {...res,source:src.replace(needle,()=>'await pinnedClient(client, '+options+');')};
  }});
  return {finish(){hook.deregister();assert.equal(seen,1);}};
}

export function checkServedPair(dir,{pin,m}){
  const actual=json(join(dir,'release.json'));
  assert.deepEqual(actual,{...pin,world:{release:null,protocol:kit.protocol,kit:kit.version}});
  const served=json(join(dir,'soul-client.json'));
  assert.deepEqual(served,{...m,minVersion:pin.minVersion});
  files(dir,served);
}
