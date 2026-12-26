import type {GLTFLoader} from 'three/addons/loaders/GLTFLoader.js';
import type {SampledEntity} from '../../../mars/viewer/engine/take/replay.ts';
import type {Template} from '../../../mars/viewer/app/engine-view/people.ts';
import {recordedBody,admittedBodyUrl} from '../../../mars/viewer/app/engine-view/recorded-body.ts';
import {worldPath} from './world-path.ts';
import {validateBodyRig} from '../../../mars/viewer/app/engine-view/body-rig.ts';
import {LOOK_MODEL} from './humanoid/look.ts';
import {firstRigs,type RigViewer} from '../../../mars/viewer/app/engine-view/rig-order.ts';
import {withRetry,type RetryOptions} from '../../../mars/viewer/lib/retry.ts';
// P1 phones: the template builders (people.ts, humanoid/compose.ts) load with the first body that needs one, not on arrival
const people=()=>import('../../../mars/viewer/app/engine-view/people.ts'),compose=()=>import('./humanoid/compose.ts');
/** Looks composed at once while a viewer is set. Each takes several turns of the page's one queue: with 200 at once all
 *  of them were done together, 40 s after the arrival, the followed Soul's too (#8116). */
export const LOOKS_AT_ONCE=16;
/** A look still not done after this long holds nobody back any more (a download that hangs), ms. */
export const LOOK_HOLDS_MS=5000;
/** Whom the page shows, by entity, first the one whose body is needed most: the Soul chosen or followed, then whom Broadcast
 *  wants to show (best first, where it says so), then whom it shows. */
export function peopleShown(chosen:string|null|undefined,broadcast:{subject:string|null;wanted?:readonly string[]}|null):string[]{return [...new Set([chosen,...(broadcast?.wanted??[]),broadcast?.subject].filter((id):id is string=>!!id))];}
/** Validated owner bodies remain separate from the stable built-in template choice. */
export class WorldBodyModels{
 readonly templates=new Map<string,Template>();private pending=new Set<string>();private composing=new Map<string,number>();private tasks=new Map<string,Promise<void>>();private failed=new Set<string>();private disposed=false;
 readonly unresolved=new Set<string>();
 /** P1 phones: while held, bodies stay unresolved (a simple figure stands in) and nothing is fetched; the next sync after
  *  release starts their loads. LiveWorld holds a new world's people on a phone until its arrival is over. */
 held=false;
 /** While held, one body all the same: of whom the page shows, or of the nearest in view; and a second one only when the page
  *  then shows somebody else. A phone asks for it before its arrival is over, so that the first person seen is not a stand-in for long. */
 first=false;private early=new Set<string>();
 /** Looks composed at once while a viewer is set; fewer on a phone, where many at once are all done late. */
 atOnce=LOOKS_AT_ONCE;
 /** Whom the page looks at: the followed Soul's look is composed alone and first, then the nearest in view. Without one
  *  (a shot, a test) every look starts at once. */
 viewer:RigViewer|null=null;
 /** Whom the page shows (`peopleShown`). The first of them whose body can be made at all is made alone; the others go ahead of the nearest. */
 shown:readonly string[]=[];
 /** Lane B1: an uploaded body is retried after 2, 5 and 10 s on a network error or HTTP 408/429/5xx (a look's kit parts
  *  retry inside the kit); after that it stays failed: the stand-in, one notice, no more requests. */
 private loader:GLTFLoader;
 private problem:(message:string)=>void;
 private retry:RetryOptions;
 constructor(loader:GLTFLoader,problem:(message:string)=>void,retry:RetryOptions={}){this.loader=loader;this.problem=problem;this.retry=retry;}
 sync(records:Readonly<Record<string,{kind:string;body?:unknown}>>,entities:Readonly<Record<string,SampledEntity>>){
  this.unresolved.clear();const looks:{id:string;p:readonly number[];start:()=>void;key:string}[]=[];const holds=(key:string)=>performance.now()-(this.composing.get(key)??-Infinity)<LOOK_HOLDS_MS;
  // how far each one's body is: made, being made, or to be asked for. Who is not in it cannot be made (failed) or holds nobody up (a download)
  const state=new Map<string,'made'|'making'|(()=>void)>();
  for(const [id,e] of Object.entries(entities)){const record=records[id];if(record?.kind!=='human')continue;const b=recordedBody(record.body,e.state);if(b?.family!=='humanoid')continue;
   // core/humanoid@2: a look composed from the shared kit, keyed by the record's model (the look key).
   const look=(b as {params?:unknown}).params;
   if(look&&typeof b.model==='string'&&LOOK_MODEL.test(b.model)){const key=b.model;if(this.templates.has(key)){state.set(id,'made');continue;}this.unresolved.add(id);if(holds(key)||this.held&&this.pending.has(key))state.set(id,'making');if(this.pending.has(key)||this.failed.has(key))continue;
    const start=()=>{if(this.pending.has(key))return;this.pending.add(key);this.composing.set(key,performance.now());
    void compose().then(m=>m.humanoidKit(this.loader).template(look)).then(t=>{if(!this.disposed)this.templates.set(key,t);},()=>{this.failed.add(key);if(!this.disposed)this.problem('A Soul’s chosen look could not be composed; a simple figure marks its position.');}).finally(()=>{this.pending.delete(key);this.composing.delete(key);});};looks.push({id,p:e.p,key,start});state.set(id,start);
    continue;}
   if(!b.modelUrl)continue;
   const key=admittedBodyUrl(b.modelUrl);if(!key){this.unresolved.add(id);continue;}if(this.templates.has(key)){state.set(id,'made');continue;}this.unresolved.add(id);if(this.held&&this.pending.has(key))state.set(id,'making');if(this.pending.has(key)||this.failed.has(key))continue;
   const start=()=>{if(this.pending.has(key))return;this.pending.add(key);
   const url=admittedBodyUrl(key,worldPath)!;
   const task=Promise.all([withRetry(()=>this.loader.loadAsync(url),this.retry),people()]).then(async([gltf,{templateFromGltfAsync}])=>{if(this.disposed){disposeModel(gltf.scene);return;}try{validateBodyRig(gltf);const template=await templateFromGltfAsync(b.model??key,gltf);if(this.disposed)disposeModel(gltf.scene);else this.templates.set(key,template);}catch(error){disposeModel(gltf.scene);throw error;}},()=>{this.failed.add(key);if(!this.disposed)this.problem('A Soul’s uploaded body could not be shown; a simple figure marks its position.');}).catch(()=>{this.failed.add(key);if(!this.disposed)this.problem('A Soul’s uploaded rig could not be shown; a simple figure marks its position.');}).finally(()=>this.pending.delete(key));this.tasks.set(key,task);};
   if(this.held)state.set(id,start);else start();
  }
  if(!this.viewer){if(!this.held)for(const l of looks)l.start();return;}
  const shown=[...new Set([this.viewer.followed,...this.shown])].filter((id):id is string=>!!id),head=shown.find(id=>state.has(id)),at=head===undefined?undefined:state.get(head);
  if(this.held){
   if(!this.first)return;
   if(typeof at==='function'){if(this.early.size<2){this.early.add(head!);at();}return;}
   if(!at&&!this.early.size){const nearest=firstRigs(looks,this.viewer,1);for(const l of looks)if(nearest.has(l.id)){this.early.add(l.id);l.start();}}
   return;
  }
  if(typeof at==='function'){at();return;}
  let free=this.atOnce-[...this.composing.keys()].filter(holds).length;if(at==='making'||free<=0||!looks.length)return;
  const ahead=new Set(shown);for(const id of shown){const l=looks.find(l=>l.id===id);if(l&&free>0){free--;l.start();}}
  const rest=looks.filter(l=>!ahead.has(l.id)),next=firstRigs(rest,this.viewer,free);for(const l of rest)if(next.has(l.id))l.start();
 }
 async readyInitial(records:Readonly<Record<string,{kind:string;body?:unknown}>>,entities:Readonly<Record<string,SampledEntity>>){
  for(const [id,e]of Object.entries(entities)){if(records[id]?.kind!=='human')continue;const body=recordedBody(records[id]?.body,e.state);if(body?.family!=='humanoid'||!body.modelUrl)continue;const key=admittedBodyUrl(body.modelUrl);if(!key)throw Error('A required Soul model URL is invalid.');if(this.failed.has(key)){this.failed.delete(key);this.tasks.delete(key);}}
  this.sync(records,entities);for(const [id,e]of Object.entries(entities)){if(records[id]?.kind!=='human')continue;const body=recordedBody(records[id]?.body,e.state);if(body?.family!=='humanoid'||!body.modelUrl)continue;const key=admittedBodyUrl(body.modelUrl)!;await this.tasks.get(key);if(!this.templates.has(key))throw Error('A required Soul body could not be prepared.');}
 }
 dispose(){this.disposed=true;for(const t of this.templates.values())disposeModel(t.gltf.scene);this.templates.clear();this.tasks.clear();}
}
function disposeModel(root:import('three').Object3D){root.traverse(o=>{const mesh=o as import('three').Mesh;if(mesh.isMesh){mesh.geometry.dispose();for(const m of [mesh.material].flat()){for(const v of Object.values(m))if(v&&typeof v==='object'&&(v as {isTexture?:boolean}).isTexture)(v as import('three').Texture).dispose();m.dispose();}}});}
