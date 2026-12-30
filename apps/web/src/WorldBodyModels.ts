import type {GLTFLoader} from 'three/addons/loaders/GLTFLoader.js';
import type {SampledEntity} from '../../../mars/viewer/engine/take/replay.ts';
import type {Template} from '../../../mars/viewer/app/engine-view/people.ts';
import {recordedBody,admittedBodyUrl} from '../../../mars/viewer/app/engine-view/recorded-body.ts';
import {worldPath} from './world-path.ts';
import {loadAlone} from './quietly.ts';
import {validateBodyRig} from '../../../mars/viewer/app/engine-view/body-rig.ts';
import {LOOK_MODEL} from './humanoid/look.ts';
import {firstRigs,type RigViewer} from '../../../mars/viewer/app/engine-view/rig-order.ts';
import {comesSoon} from './rendering/newly-come.ts';
import {withRetry,type RetryOptions} from '../../../mars/viewer/lib/retry.ts';
// P1 phones: the template builders (people.ts, humanoid/compose.ts) load with the first body that needs one, not on arrival
const people=()=>import('../../../mars/viewer/app/engine-view/people.ts'),compose=()=>import('./humanoid/compose.ts');
/** Looks composed at once while a viewer is set. Each takes several turns of the page's one queue: with 200 at once all
 *  of them were done together, 40 s after the arrival, the followed Soul's too (#8116). */
export const LOOKS_AT_ONCE=16;
/** A look still not done after this long holds nobody back any more (a download that hangs), ms. */
export const LOOK_HOLDS_MS=5000;
/** Validated owner bodies remain separate from the stable built-in template choice. */
export class WorldBodyModels{
 readonly templates=new Map<string,Template>();private pending=new Set<string>();private composing=new Map<string,number>();private tasks=new Map<string,Promise<void>>();private failed=new Set<string>();private disposed=false;
 readonly unresolved=new Set<string>();
 /** P1 phones: while held, bodies stay unresolved (a simple figure stands in) and nothing is fetched; the next sync after
  *  release starts their loads. LiveWorld holds a new world's people on a phone until its arrival is over. */
 held=false;
 /** Whom the page looks at: the followed Soul's look is composed alone and first, then the nearest in view. Without one
  *  (a shot, a test) every look starts at once. */
 viewer:RigViewer|null=null;
 /** Lane B1: an uploaded body is retried after 2, 5 and 10 s on a network error or HTTP 408/429/5xx (a look's kit parts
  *  retry inside the kit); after that it stays failed: the stand-in, one notice, no more requests. */
 private loader:GLTFLoader;
 private problem:(message:string)=>void;
 private retry:RetryOptions;
 constructor(loader:GLTFLoader,problem:(message:string)=>void,retry:RetryOptions={}){this.loader=loader;this.problem=problem;this.retry=retry;}
 /** A Soul is expected: what every look needs comes now, not when its body stands there as a simple figure. In a world
  *  without a Soul nothing has asked for it yet. While held, after that. One part alone: the people's code comes with it,
  *  and of two that fail `loadAlone` notes one. A failure is the first look's to say: it asks again. */
 expect(){this.expected=true;if(this.held||this.disposed)return;this.expected=false;void loadAlone(compose).then(m=>m.humanoidKit(this.loader).warm()).catch(()=>{});}
 private expected=false;
 sync(records:Readonly<Record<string,{kind:string;body?:unknown}>>,entities:Readonly<Record<string,SampledEntity>>){
  if(this.expected&&!this.held)this.expect();
  this.unresolved.clear();const looks:{id:string;p:readonly number[];start:()=>void;key:string}[]=[];const holds=(key:string)=>performance.now()-(this.composing.get(key)??-Infinity)<LOOK_HOLDS_MS;let alone=false;
  for(const [id,e] of Object.entries(entities)){const record=records[id];if(record?.kind!=='human')continue;const b=recordedBody(record.body,e.state);if(b?.family!=='humanoid')continue;
   // core/humanoid@2: a look composed from the shared kit, keyed by the record's model (the look key).
   const look=(b as {params?:unknown}).params;
   if(look&&typeof b.model==='string'&&LOOK_MODEL.test(b.model)){const key=b.model;if(this.templates.has(key))continue;this.unresolved.add(id);if(this.viewer&&id===this.viewer.followed&&holds(key))alone=true;if(this.held||this.pending.has(key)||this.failed.has(key))continue;
    looks.push({id,p:e.p,key,start:()=>{if(this.pending.has(key))return;this.pending.add(key);this.composing.set(key,performance.now());
    // #11800: named at once, so that a body's programs are made meanwhile. Composed, it no longer holds the others back; its marker stays until the page can draw it without a wait
    void compose().then(async m=>{void comesSoon.ready?.(m.anyBody());const t=await m.humanoidKit(this.loader).template(look);this.composing.delete(key);await comesSoon.ready?.(m.anyBody());return t;}).then(t=>{if(!this.disposed)this.templates.set(key,t);},()=>{this.failed.add(key);if(!this.disposed)this.problem('A Soul’s chosen look could not be composed; a simple figure marks its position.');}).finally(()=>{this.pending.delete(key);this.composing.delete(key);});}});
    continue;}
   if(!b.modelUrl)continue;
   const key=admittedBodyUrl(b.modelUrl);if(!key){this.unresolved.add(id);continue;}if(this.templates.has(key))continue;this.unresolved.add(id);if(this.held||this.pending.has(key)||this.failed.has(key))continue;this.pending.add(key);
   const url=admittedBodyUrl(key,worldPath)!;
   const task=Promise.all([withRetry(()=>this.loader.loadAsync(url),this.retry),people()]).then(async([gltf,{templateFromGltfAsync}])=>{if(this.disposed){disposeModel(gltf.scene);return;}try{validateBodyRig(gltf);const template=await templateFromGltfAsync(b.model??key,gltf);if(this.disposed)disposeModel(gltf.scene);else this.templates.set(key,template);}catch(error){disposeModel(gltf.scene);throw error;}},()=>{this.failed.add(key);if(!this.disposed)this.problem('A Soul’s uploaded body could not be shown; a simple figure marks its position.');}).catch(()=>{this.failed.add(key);if(!this.disposed)this.problem('A Soul’s uploaded rig could not be shown; a simple figure marks its position.');}).finally(()=>this.pending.delete(key));this.tasks.set(key,task);
  }
  if(!this.viewer){for(const l of looks)l.start();return;}
  const followed=looks.find(l=>l.id===this.viewer!.followed);
  if(followed){followed.start();return;}
  const free=LOOKS_AT_ONCE-[...this.composing.keys()].filter(holds).length;if(alone||free<=0||!looks.length)return;
  const next=firstRigs(looks,this.viewer,free);for(const l of looks)if(next.has(l.id))l.start();
 }
 async readyInitial(records:Readonly<Record<string,{kind:string;body?:unknown}>>,entities:Readonly<Record<string,SampledEntity>>){
  for(const [id,e]of Object.entries(entities)){if(records[id]?.kind!=='human')continue;const body=recordedBody(records[id]?.body,e.state);if(body?.family!=='humanoid'||!body.modelUrl)continue;const key=admittedBodyUrl(body.modelUrl);if(!key)throw Error('A required Soul model URL is invalid.');if(this.failed.has(key)){this.failed.delete(key);this.tasks.delete(key);}}
  this.sync(records,entities);for(const [id,e]of Object.entries(entities)){if(records[id]?.kind!=='human')continue;const body=recordedBody(records[id]?.body,e.state);if(body?.family!=='humanoid'||!body.modelUrl)continue;const key=admittedBodyUrl(body.modelUrl)!;await this.tasks.get(key);if(!this.templates.has(key))throw Error('A required Soul body could not be prepared.');}
 }
 dispose(){this.disposed=true;for(const t of this.templates.values())disposeModel(t.gltf.scene);this.templates.clear();this.tasks.clear();}
}
function disposeModel(root:import('three').Object3D){root.traverse(o=>{const mesh=o as import('three').Mesh;if(mesh.isMesh){mesh.geometry.dispose();for(const m of [mesh.material].flat()){for(const v of Object.values(m))if(v&&typeof v==='object'&&(v as {isTexture?:boolean}).isTexture)(v as import('three').Texture).dispose();m.dispose();}}});}
