// validate.mjs as an owner runs it: from a folder that holds the kit's files under the names it imports them by, as
// v2/tools/import-body lays them out. Its admission rules have their own rows (../monster, ../robot, v2/tools/import-body);
// here are its report, its preview page and its refusals. The body is the ghost, a rigid one.
import {test} from 'node:test';
import assert from 'node:assert/strict';
import {cpSync,mkdtempSync,readFileSync,rmSync,symlinkSync,writeFileSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {spawnSync} from 'node:child_process';
import {authorGhost} from '../ghost/author.mjs';

const root=new URL('../../../../',import.meta.url),ghost=authorGhost();
const FILES={'validate.mjs':'tools/make/body-authoring/validate.mjs','rig.ts':'tools/make/body-authoring/admit/rig.ts','upload-validation.ts':'tools/make/body-authoring/admit/validate.ts',
 'action-profile.ts':'packages/protocol/src/action-profile.ts','motion.ts':'packages/protocol/src/body-motion.ts'};
const NO_HANDS='This profile has no hands, seat, swim or ride adaptations.';
/** A folder with the kit and one body; `run` is `node validate.mjs …` in it. */
function kit(t,manifest=ghost.manifest,bytes=ghost.bytes){
 const dir=mkdtempSync(join(tmpdir(),'body-kit-'));t.after(()=>rmSync(dir,{recursive:true,force:true}));
 for(const [to,from]of Object.entries(FILES))cpSync(new URL(from,root),join(dir,to));
 writeFileSync(join(dir,'admission.ts'),readFileSync(new URL('tools/make/body-authoring/admit/admission.ts',root),'utf8')
  .replace('../../../../packages/protocol/src/body-motion.ts','./motion.ts').replace('../../../../packages/protocol/src/action-profile.ts','./action-profile.ts'));
 writeFileSync(join(dir,'contract.json'),JSON.stringify({types:['humanoid','ceramic','floater'],profiles:{rigid:{otherPhysical:{supported:false,reason:NO_HANDS}}}}));
 writeFileSync(join(dir,'body.glb'),bytes);writeFileSync(join(dir,'manifest.json'),JSON.stringify(manifest));
 const run=(...args)=>spawnSync(process.execPath,args,{cwd:dir,encoding:'utf8'});
 return {dir,run,shown:file=>{const page=readFileSync(join(dir,file),'utf8');return {page,data:JSON.parse(page.match(/const D=(\{.*?\}),R=D\.report/s)[1])};}};
}

test('the report: profile, adapters, budgets and each refused action with its reason; the preview shows the same report',t=>{
 const k=kit(t),r=k.run('validate.mjs','body.glb','manifest.json','--report','--preview','preview.html');
 assert.equal(r.status,0,r.stderr);const {valid,report,warnings}=JSON.parse(r.stdout);
 assert.equal(valid,true);assert.equal(warnings,undefined);assert.deepEqual(report.warnings,[]);
 assert.equal(report.profile,'rigid');assert.equal(report.world.typeAllowed,true);assert.deepEqual(report.requirements.adapters.present,['idle','move','rest','dance']);
 for(const a of ['sit','pick-up','swim','ride','partner-dance'])assert.equal(report.actions.refused.find(x=>x.action===a)?.reason,NO_HANDS,a);
 assert.ok(report.actions.supported.some(a=>a.action==='dance'));
 assert.equal(report.measured.fps,null);assert.equal(report.measured.contacts,null);assert.equal(report.repeated.copies[2].triangles,report.repeated.copies[0].triangles*20);
 assert.ok(report.budgets.every(b=>b.remaining>=0));
 const {page,data}=k.shown('preview.html');
 assert.match(page,/Visual preview only/);assert.ok(page.includes(report.assetId));assert.deepEqual(data.report.actions.refused,report.actions.refused);
 assert.match(page,/<h4>Refused, with reasons<\/h4><ul id="refused"><\/ul>/);
});

test('a body over a budget is refused with the field, the measured value and the limit; one whose rights nobody confirmed, by name',t=>{
 const b=ghost.bytes,n=b.readUInt32LE(12),j=JSON.parse(b.toString('utf8',20,20+n));j.meshes[0].primitives=Array(5).fill(j.meshes[0].primitives[0]);
 const text=Buffer.from(JSON.stringify(j)),json=Buffer.alloc(Math.ceil(text.length/4)*4,32);text.copy(json);
 const big=Buffer.concat([b.subarray(0,20),json,b.subarray(20+n)]);big.writeUInt32LE(big.length,8);big.writeUInt32LE(json.length,12);
 const r=kit(t,ghost.manifest,big).run('validate.mjs','body.glb','manifest.json','--report');
 assert.equal(r.status,1);assert.deepEqual(JSON.parse(r.stderr).error.details,{field:'drawCalls',measured:5,limit:4});
 const mine=kit(t,{...ghost.manifest,rightsConfirmed:false}).run('validate.mjs','body.glb','manifest.json');
 assert.equal(mine.status,1);assert.equal(JSON.parse(mine.stderr).error.code,'body.rights');
});

test('a name cannot leave the preview\'s data; the validator runs through a symlinked path',t=>{
 const name="x$'y$&z\u2028</script>",k=kit(t,{...ghost.manifest,name});symlinkSync(k.dir,join(k.dir,'link'));
 const r=k.run(join(k.dir,'link','validate.mjs'),'body.glb','manifest.json','--preview','p.html');
 assert.equal(r.status,0,r.stderr);assert.equal(JSON.parse(r.stdout).valid,true);
 const {page,data}=k.shown('p.html');assert.equal(page.split('</script>').length-1,2,'the import map and the module script, nothing injected');assert.equal(data.manifest.name,name);
});

test('a rigid body without motion is admitted: the report and the preview say so, and the preview draws it still',t=>{
 const {motion:_,...still}=ghost.manifest,k=kit(t,still),r=k.run('validate.mjs','body.glb','manifest.json','--report','--preview','p.html');
 assert.equal(r.status,0,r.stderr);const out=JSON.parse(r.stdout);
 assert.equal(out.valid,true);assert.match(out.warnings[0],/No motion adapters were submitted/);
 assert.deepEqual(out.report.requirements.adapters.present,[]);assert.match(out.report.requirements.adapters.note,/draws this body still/);
 assert.ok(out.report.actions.refused.some(a=>a.action==='dance'&&/motion\.dance/.test(a.reason)));
 const {page}=k.shown('p.html');assert.match(page,/if\(rigid&&!M\.motion\)\{body\.parent\.position\.y=1\.45;\}/);assert.match(page,/<p id="warn" class="banner" hidden><\/p>/);
});
