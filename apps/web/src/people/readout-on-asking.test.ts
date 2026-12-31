// The pose readout (bones()) is worked out when somebody asks, not for every body in every picture. Whoever asks gets the pose of the last drawn
// picture, to the last digit as if it had been read at once.
import test from 'node:test';
import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';
import {fileURLToPath} from 'node:url';
import * as THREE from 'three';
import {GLTFLoader} from 'three/addons/loaders/GLTFLoader.js';
import {templateFromGltf} from './people.ts';
import {CHARACTER_WIRE} from './character-wire.ts';
import {HumanViews,setHumanGround,type Diag,type SampledHuman} from './humans.ts';

const rigDir=process.env.HUMAN_RIG_DIR??fileURLToPath(new URL('../../../../mars/viewer/public/modular/environment/',import.meta.url));
const loader=new GLTFLoader();loader.register(()=>({name:'readout-test-material',loadMaterial:async()=>new THREE.MeshStandardMaterial()}));
const read=async(file:string)=>{const b=await readFile(rigDir+'/'+file);return loader.parseAsync(b.buffer.slice(b.byteOffset,b.byteOffset+b.byteLength),'');};
const mesh=await read(CHARACTER_WIRE.woman.mesh);mesh.animations=(await read(CHARACTER_WIRE.woman.clips)).animations;
const woman=templateFromGltf('woman',mesh);

type View={diag?:Diag;told?:()=>Diag;steps?:unknown};
type Inside={views:Map<string,View>;pose(v:View,...rest:unknown[]):void};
const inside=(v:HumanViews)=>v as unknown as Inside;
/** Fourteen bodies that move, each in its own way; what they do changes every 40 pictures. */
const DOES:Partial<SampledHuman>[]=[{activity:'idle'},{activity:'wave'},{activity:'tell-story'},{activity:'sit',baseActivity:'sit'},{activity:'lie'},{activity:'pushups'},{activity:'eat',baseActivity:'sit'},{activity:'point'},
  {activity:'swim'},{activity:'dance'},{activity:'nap'},{activity:'sit-ground'},{activity:'carry',carryWeight:.6},{activity:'reach'}];
const far=(does:Partial<SampledHuman>)=>does.activity==='carry'?.8:.4;
const frame=(k:number):SampledHuman[]=>DOES.map((_,i)=>{
  const turn=Math.floor(k/40),does=DOES[(i+turn)%DOES.length],walks=(i+turn)%4===0,x=(i%5)*2,z=Math.floor(i/5)*2,hands=does.activity==='carry'||does.activity==='reach';
  const p:[number,number,number]=[x+(walks?(k%40)*.02:0),0,z];
  return {id:'p'+i,p,yaw:.2*i+k*.004,walk:walks?1:0,walkDist:walks?(k%40)*.02:0,bodyModel:'woman',baseActivity:'idle',...(walks?{activity:'walk'}:does),
    // a load at the end of the arms, whose weight comes and goes from one picture to the next: what the next frame says is not what was drawn
    ...(does.activity==='carry'&&k%2?{carryWeight:undefined}:{}),
    ...(hands&&!walks?{hands:{left:[p[0]+far(does),.9+.004*(k%40),p[2]-.2],right:[p[0]+far(does),.9+.004*(k%40),p[2]+.2]} as SampledHuman['hands']}:{})};
});
const crowd=()=>{const v=new HumanViews();v.setBodyTemplates(new Map([['woman',woman]]));return v;};
const draw=(v:HumanViews,k:number)=>{v.setFrame(frame(k),1000+k/60);v.render(1);};
/** Reads every body the moment it is posed, as the page did in every picture. */
const readAtOnce=(v:HumanViews)=>{
  const at=new Map<View,Diag>(),i=inside(v),pose=i.pose.bind(v);
  i.pose=(view,...rest)=>{pose(view,...rest);at.set(view,structuredClone(view.told!()));};
  return (id:string)=>at.get(i.views.get(id)!)!;
};
const readout=(b:ReturnType<HumanViews['bones']>[string])=>structuredClone(Object.fromEntries(Object.entries(b).filter(([k])=>!OWN.has(k))));
const OWN=new Set(['activity','base','ankleH','armLen','walkW','variety','template','body','armFit','on','goal','dims']); // read from the body itself when asked, as before
const matrices=(v:HumanViews,id:string)=>{const out:number[][]=[],h=v.bodyObject(id)!;h.updateMatrixWorld(true);h.traverse(o=>{out.push([...o.matrixWorld.elements]);});return out;};
const apart=(a:number[][],b:number[][])=>Math.max(...a.map((m,i)=>Math.max(...m.map((x,j)=>Math.abs(x-b[i][j])))));
const ground=(run:()=>void)=>()=>{setHumanGround(()=>0);try{run();}finally{setHumanGround(null);}};

test('read when asked is read at once, to the last digit, on moving bodies; and reading moves nobody',ground(()=>{
  const now=crowd(),later=crowd(),told=readAtOnce(now),sources=new Set<unknown>();let seen=0;
  for(let k=0;k<560;k++){
    draw(now,k);draw(later,k);
    for(const id of inside(now).views.keys())assert.deepEqual(matrices(later,id),matrices(now,id),`${id}, picture ${k}: posed alike, asked or not`);
    if(k%7)continue;
    // also when the next frame is in already and not yet drawn
    if(k%2)later.setFrame(frame(k+1),1000+(k+1)/60);
    // and when the page has moved the body on since: a boat under it, and its knees, feet and hands with it
    const back:(()=>void)[]=[],moved=k%3===0?[...inside(later).views.keys()].map(id=>{
      const h=later.bodyObject(id)!;
      h.traverse(o=>{const p=o.position.clone(),q=o.quaternion.clone(),limb=/^(LowerLeg|Foot|Wrist)[LR]$/.test(o.name);if(o!==h&&!limb)return;
        back.push(()=>{o.position.copy(p);o.quaternion.copy(q);});o.position.y+=limb?.05:.25;o.rotation.x+=limb?.4:0;o.rotation.y+=limb?0:.3;});
      return [id,matrices(later,id)] as const;
    }):[];
    const all=later.bones();
    for(const [id,was] of moved)assert(apart(matrices(later,id),was)<1e-9,`${id}, picture ${k}: where the page had put it`);
    for(const [id,b] of Object.entries(all)){assert.deepEqual(readout(b),JSON.parse(JSON.stringify(told(id))),`${id}, picture ${k}`);for(const a of b.arms)sources.add(a.source);seen++;}
    assert.deepEqual(later.bones(),all,'asked again');
    for(const f of back)f();
  }
  assert.equal(seen,80*DOES.length);assert(sources.size>=3,'arms with several kinds of target: '+[...sources].join());
}));

test('nobody asks: nothing is worked out',ground(()=>{
  const v=crowd();for(let k=0;k<5;k++)draw(v,k);
  for(const view of inside(v).views.values()){assert.equal(view.diag,undefined);assert.equal(typeof view.told,'function');}
  v.bones('p1');assert.deepEqual([...inside(v).views].filter(([,view])=>view.diag).map(([id])=>id),['p1'],'only the one asked for');
}));

test('between two pictures: a body the last one left out is told as that picture has it, not as it was last posed',ground(()=>{
  const all=crowd(),some=crowd();let left=0;
  // everything lies behind the camera's back and out of its view: a body is posed now and then only
  some.viewer={eye:new THREE.Vector3(60,2,3),frustum:new THREE.Frustum(...Array.from({length:6},()=>new THREE.Plane(new THREE.Vector3(1,0,0),-50))),nearM:40,farM:90,sun:null} as unknown as HumanViews['viewer'];
  for(let k=0;k<400;k++){
    // (#12132: far off nobody steps round as they turn; so nobody does in the crowd they are compared with)
    for(const v of inside(all).views.values())v.steps=undefined;
    draw(all,k);draw(some,k);if(k<30||k%13)continue;
    const out=Object.keys(frame(k)).map(i=>'p'+i).filter(id=>!some.posedOnLastDraw(id)),want=all.bones(),got=some.bones();
    for(const id of out){left++;
      assert.equal(got[id].activity,want[id].activity);
      const far=Math.max(...got[id].feet.flatMap((f,i)=>f.map((x,j)=>Math.abs(x-want[id].feet[i][j]))),...got[id].arms.flatMap((a,i)=>a.palm.map((x,j)=>Math.abs(x-want[id].arms[i].palm[j]))));
      assert(far<=2e-4,`${id}, picture ${k}: ${far} m from where a body posed in every picture is`);
    }
  }
  assert(left>50,left+' asked for while left out');
}));
