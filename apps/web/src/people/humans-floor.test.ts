import test from 'node:test';
import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';
import {fileURLToPath} from 'node:url';
import * as THREE from 'three';
import {GLTFLoader} from 'three/addons/loaders/GLTFLoader.js';
import {templateFromGltf} from './people.ts';
import {lastPostureChange} from './posture-transition.ts';
import {HumanViews, setHumanGround, type SampledHuman} from './humans.ts';

// Actual production geometry, skeleton and clips. Texture decoding is immaterial to skinned surface contact.
async function template(height?:number) {
  const loader = new GLTFLoader();
  loader.register(() => ({name:'contact-test-material',loadMaterial:async()=>new THREE.MeshStandardMaterial()}));
  const root = process.env.HUMAN_RIG_DIR ?? fileURLToPath(new URL('../../../../mars/viewer/public/modular/environment/', import.meta.url));
  const read = async (name:string) => { const b=await readFile(root+'/'+name);return loader.parseAsync(b.buffer.slice(b.byteOffset,b.byteOffset+b.byteLength),''); };
  const mesh=await read('animated-casual.mesh.glb'), clips=await read('clips-ual.glb');
  mesh.animations=clips.animations;if(height)mesh.scene.userData.humanoid={look:{height}};
  return templateFromGltf('casual',mesh);
}

test('actual rig plants both push-up feet throughout entry, repetitions and exit without moving the recorded root',async()=>{
  const views=new HumanViews(); const rigTemplate=await template();views.setTemplates([rigTemplate]); setHumanGround(()=>0);
  const sample=(time:number,activity:string,age:number,from:string)=>{
    const person:SampledHuman={id:'contact-rig',p:[1,0,0],yaw:0,walk:0,walkDist:0,activity,activityAge:age,postureChange:{from,to:activity,age}};
    views.setFrame([person],time);views.render(1);
    return views.meshPoints(person.id,1);
  };
  const metrics = () => {
    const out:Record<string,{n:number;min:number;max:number}>={};
    views.bodyObject('contact-rig')!.traverse(o=>{
      const m=o as THREE.SkinnedMesh;if(!m.isSkinnedMesh||m.userData.bodyDraw)return;
      const pos=m.geometry.getAttribute('position'),si=m.geometry.getAttribute('skinIndex'),sw=m.geometry.getAttribute('skinWeight');
      if(!si||!sw)return;
      const p=new THREE.Vector3();
      for(let i=0;i<pos.count;i++){
        let k=0;for(let j=1;j<4;j++)if(sw.getComponent(i,j)>sw.getComponent(i,k))k=j;
        const name=m.skeleton.bones[si.getComponent(i,k)]?.name??'';
        const part=/^(Foot|Toe)/.test(name)?'foot':/^(UpperLeg|LowerLeg)/.test(name)?'leg':/^(Wrist|Thumb|Index|Middle|Ring|Pinky)/.test(name)?'hand':null;
        if(!part)continue;const side=/L$/.test(name)?'L':/R$/.test(name)?'R':null;if(!side)continue;
        m.getVertexPosition(i,p).applyMatrix4(m.matrixWorld);const r=out[part+side]??={n:0,min:Infinity,max:-Infinity};r.n++;r.min=Math.min(r.min,p.y);r.max=Math.max(r.max,p.y);
      }
    });return out;
  };
  const check=(label:string,planted:boolean)=>{
    const rows=metrics();
    const root=views.bodyObject('contact-rig')!.position;if(!label.startsWith('back'))assert.ok(Math.abs(root.x-1)<1e-8&&Math.abs(root.z)<1e-8,'native horizontal placement is retained');
    if(!label.startsWith('back'))assert.ok(root.y>=-1e-8&&root.y<=.061,'only the bounded authored plank layout offset is applied');
    for(const side of ['L','R']){
      for(const part of ['foot','leg','hand'])assert.ok(rows[part+side]?.n>50,part+side+' is nonvacuous');
      assert.ok(rows['foot'+side].min>=-.015,`${label} ${side} foot penetration ${rows['foot'+side].min}`);
      assert.ok(rows['leg'+side].min>=-.015,`${label} ${side} leg penetration ${rows['leg'+side].min}`);
      assert.ok(rows['hand'+side].min>=-.015,`${label} ${side} hand penetration ${rows['hand'+side].min}`);
      if(planted){
        assert.ok(rows['foot'+side].min<=.025,`${label} ${side} floating ${rows['foot'+side].min}`);

      }
    }
  };
  for(let time=0;time<4;time+=.025){sample(time,'pushups',time,'idle');check('entry/repetitions '+time,time>=.6);}
  for(let age=0;age<1;age+=.025){sample(4+age,'idle',age,'pushups');check('exit '+age,false);}
  for(const activity of ['situps','stargaze']){
    for(let age=0;age<3;age+=.05){sample(10+age,activity,age,'idle');check('back entry '+activity+' '+age,false);}
    for(let age=0;age<1.7;age+=.05){sample(13+age,'idle',age,activity);check('back exit '+activity+' '+age,false);}
  }
  // Sampling the same time again after another time must not accumulate an IK/holder correction.
  const a=sample(1.2,'pushups',1.2,'idle'); sample(2.8,'pushups',2.8,'idle');
  const b=sample(1.2,'pushups',1.2,'idle');
  assert.equal(a.length,b.length);
  for(let i=0;i<a.length;i++)assert.ok(a[i].p.every((x,j)=>Math.abs(x-b[i].p[j])<1e-5),'surface evaluation is repeatable');
  const times=[0,1,1.35,1.42,1.5,1.53,2.2,2.25,3.8], acts=['idle','situps','idle','pushups','idle','situps','idle','pushups','idle'];
  const interrupted=(time:number)=>{
    let k=0;while(k+1<times.length&&times[k+1]<=time)k++;
    const pc=lastPostureChange(times,acts,k,time,1,()=>undefined);
    views.setFrame([{id:'contact-rig',p:[1,0,0],yaw:0,walk:0,walkDist:0,activity:acts[k],activityAge:time-times[k],...(acts[k]==='idle'?{restAge:time-times[k]}:{}),...(pc?{postureChange:pc}:{})}],time);views.render(1);
    return views.meshPoints('contact-rig',1);
  };
  for(const time of times.slice(1)){
    const before=interrupted(time-1e-5),after=interrupted(time+1e-5);
    let delta=0;for(let i=0;i<before.length;i++)delta=Math.max(delta,Math.hypot(...before[i].p.map((x,j)=>x-after[i].p[j])));
    assert.ok(delta<.015,`recorded interruption at ${time} moves surface ${delta}m`);
  }
  for(const [from,to,ends] of [
    ['idle','pushups',[.6,.9]],['pushups','idle',[.6,.9]],['idle','situps',[.9,1.2]],['situps','idle',[.25,1.25,1.55]],['pushups','situps',[.45,1,1.3]],['situps','pushups',[.25,.8,1.25]],
  ] as const){
    const at=(age:number)=>{views.setFrame([{id:'contact-rig',p:[1,0,0],yaw:0,walk:0,walkDist:0,activity:to,activityAge:age,...(to==='idle'?{restAge:age}:{}),postureChange:{from,to,age,fromAge:5}}],20+age);views.render(1);return views.meshPoints('contact-rig',1);};
    for(const end of ends){const a=at(end-1e-5),b=at(end+1e-5);let delta=0;for(let i=0;i<a.length;i++)delta=Math.max(delta,Math.hypot(...a[i].p.map((x,j)=>x-b[i].p[j])));assert.ok(delta<.015,`${from}->${to} phase ${end} moves surface ${delta}m`);}
  }
  const seated=(time:number,activity:string,age:number,released?:number)=>{views.setFrame([{id:'contact-rig',p:[1,0,0],yaw:0,walk:0,walkDist:0,activity,baseActivity:'sit',seatHeight:.45,activityAge:age,...(released===undefined?activity==='wave'?{waveSamples:[{age}]}:{}:{prevActivity:'wave',prevBaseActivity:'sit',prevWaveDuration:2,waveSamples:[{released,duration:2}]})}],time);views.render(1);return views.meshPoints('contact-rig',1);};
  const distance=(a:ReturnType<typeof seated>,b:ReturnType<typeof seated>)=>Math.max(...a.map((p,i)=>Math.hypot(...p.p.map((x,j)=>x-b[i].p[j]))));
  assert.ok(distance(seated(50,'sit',5),seated(50+1e-5,'wave',1e-5))<.015,'seated wave enters from actual seated pose');
  assert.ok(distance(seated(52-1e-5,'wave',2-1e-5),seated(52+1e-5,'sit',1e-5,1e-5))<.015,'seated wave release retains attained arm pose');
  assert.ok(distance(seated(55,'sit',3,3),seated(55,'sit',3))<.015,'seated wave returns to the seated library pose');
  seated(55,'sit',3);const seatRoot=views.bodyObject('contact-rig')!.position.clone();seated(55,'cheer',3);assert.ok(seatRoot.distanceTo(views.bodyObject('contact-rig')!.position)<1e-5,'a seated overlay cannot add a whole-body hop');
  const native=(p:[number,number,number],yaw:number)=>{views.setFrame([{id:'contact-rig',p,yaw,walk:0,walkDist:0,activity:'pushups',activityAge:.1,postureChange:{from:'idle',to:'pushups',age:.1,fromAge:3}}],60.1);views.render(1);return views.meshPoints('contact-rig',1);};
  const first=native([1,0,0],0);native([4,0,-2],1.2);assert.ok(distance(first,native([1,0,0],0))<1e-5,'native root/yaw changes do not seed a stale cached origin');
  const moving=(age:number,dx=0,dz=0,retainedIdle=false)=>{const time=70+age;views.setFrame([{id:'contact-rig',p:[1+age+dx,0,dz],yaw:0,walk:Math.min(1,age/.2),walkDist:age,activity:'walk',activityAge:age,postureChange:{from:'stargaze',to:retainedIdle?'idle':'walk',age,fromAge:5}}],time);views.render(1);assert.ok(Math.abs(views.bodyObject('contact-rig')!.position.x-(1+age+dx))<1.1,'only cosmetic layout offsets accompany the current root');return views.meshPoints('contact-rig',1);};
  const oldFloor=()=>{views.setFrame([{id:'contact-rig',p:[1,0,0],yaw:0,walk:0,walkDist:0,activity:'stargaze',activityAge:5}],70);views.render(1);return views.meshPoints('contact-rig',1);};
  assert.ok(distance(oldFloor(),moving(1e-5))<.015,'floor-to-motion starts from the actual drawn floor pose');
  const anchored=moving(.7),translated=moving(.7,3,2);const translationError=Math.max(...anchored.map((p,i)=>Math.hypot(translated[i].p[0]-p.p[0]-3,translated[i].p[1]-p.p[1],translated[i].p[2]-p.p[2]-2)));assert.ok(translationError<.0003,'current-root translation equivariance within meshPoints 0.1mm quantization: '+translationError);
  let priorHead=-Infinity;for(let age=0;age<1.5;age+=.025){const points=moving(age),head=Math.max(...points.filter(p=>p.part==='head').map(p=>p.p[1]));if(age>.3)assert.ok(head>=priorHead-.04,'moving get-up head dip at '+age+': '+priorHead+' -> '+head);priorHead=head;}
  assert.ok(distance(moving(1.25-1e-12),moving(1.25+1e-12))<.015,'a rise rounded to phase one holds the terminal clip frame rather than wrapping to lying');
  for(const end of [.25,1.25,1.55]){const a=moving(end-1e-5),b=moving(end+1e-5),d=distance(a,b);if(d>=.015){const i=a.findIndex((p,i)=>Math.hypot(...p.p.map((x,j)=>x-b[i].p[j]))===d);console.log('MOVING_PHASE',end,d,a[i],b[i]);}assert.ok(d<.015,'moving-root get-up phase '+end+' surface '+d+'m');}
  for(const end of [.25,1.25,1.55])assert.ok(distance(moving(end-1e-5,0,0,true),moving(end+1e-5,0,0,true))<.015,'short idle gap retains floor-to-motion phase continuity '+end);
  for(const walk of [.05,.103,.25,.49]){const p:[number,number,number]=[1.067,0,-.019];views.setFrame([{id:'contact-rig',p,yaw:-.274,walk,walkDist:.067,activity:'stargaze',activityAge:2.115}],82+walk);views.render(1);assert.deepEqual(p,[1.067,0,-.019],'native input root remains authoritative');const points=views.meshPoints('contact-rig',1);for(const part of ['leg','foot']){const skin=points.filter(x=>x.part===part);assert(skin.length>0);assert(Math.min(...skin.map(x=>x.p[1]))>=-.015,'free floor '+part+' remains above penetration tolerance while movement weight ramps '+walk);}}
  // Original runtime cancellation witness: walking ends while its underlying stargaze form remains active.
  // The current activity owns free floor support even though its transition origin is locomotion.
  const cancelled=(time:number,weight=.5)=>{
    const age=Math.max(0,time),idleAge=Math.max(0,age-.9);
    const walked={from:'stargaze',to:'walk',age:1.6+age,fromAge:2.9};
    const returning={from:'walk',to:'stargaze',age,fromAge:1.6,fromWalk:{weight,distance:2.31},before:walked};
    const activity=age<.9?'stargaze':'idle';
    views.setFrame([{id:'contact-rig',p:[3.224,0,-.626],yaw:-.274,walk:Math.max(0,weight*(1-age/.2)),walkDist:2.31,activity,activityAge:age<.9?age:idleAge,...(activity==='idle'?{restAge:idleAge}:{}),postureChange:age<.9?returning:{from:'stargaze',to:'idle',age:idleAge,fromAge:.9,before:returning}}],90+age);views.render(1);
    return views.meshPoints('contact-rig',1);
  };
  for(const weight of [.2,.5,1]){views.setFrame([{id:'contact-rig',p:[3.224,0,-.626],yaw:-.274,walk:weight,walkDist:2.31,activity:'walk',activityAge:1.6-1e-5,postureChange:{from:'stargaze',to:'walk',age:1.6-1e-5,fromAge:2.9}}],90-1e-5);views.render(1);
  const priorWalk=views.meshPoints('contact-rig',1);assert.ok(distance(priorWalk,cancelled(1e-5,weight))<.015,'walk cancellation starts from the actual moving pose '+weight);}
  for(let age=0;age<2.6;age+=.025){cancelled(age);const rows=metrics();for(const part of ['footL','footR','legL','legR','handL','handR'])assert.ok(rows[part].min>=-.015,`walk cancellation ${age} ${part} penetration ${rows[part].min}`);}
  for(const boundary of [.2,.6,.9,1.15,2.15,2.45]){const pa=cancelled(boundary-1e-5),pb=cancelled(boundary+1e-5),d=distance(pa,pb);if(d>=.015){const i=pa.findIndex((p,i)=>Math.hypot(...p.p.map((x,j)=>x-pb[i].p[j]))===d);console.log('CANCEL_BOUNDARY',boundary,d,pa[i],pb[i]);}assert.ok(d<.015,'walk cancellation phase surface continuity '+boundary+' delta '+d);};
  const cancelPose=cancelled(.6);cancelled(1.7);assert.ok(distance(cancelPose,cancelled(.6))<1e-5,'walk cancellation surface evaluation is order independent');
  views.clear();setHumanGround(null);
});

test('on a raised thing the legs lie on the thing while the sky is watched, and stand on the ground beside it in sit-ups',async()=>{
  const views=new HumanViews();views.setTemplates([await template()]);setHumanGround(()=>0);
  const up=.8,lowest=(activity:string)=>{
    const person:SampledHuman={id:'raised',p:[1,0,0],yaw:0,walk:0,walkDist:0,activity,activityAge:5,seatHeight:up};
    views.setFrame([person],5);views.render(1);
    const out={L:Infinity,R:Infinity},p=new THREE.Vector3();let n=0;
    views.bodyObject('raised')!.traverse(o=>{
      const m=o as THREE.SkinnedMesh;if(!m.isSkinnedMesh||m.userData.bodyDraw)return;
      const pos=m.geometry.getAttribute('position'),si=m.geometry.getAttribute('skinIndex'),sw=m.geometry.getAttribute('skinWeight');if(!si||!sw)return;
      for(let i=0;i<pos.count;i++){
        let k=0;for(let j=1;j<4;j++)if(sw.getComponent(i,j)>sw.getComponent(i,k))k=j;
        const leg=/^(Foot|Toe|LowerLeg|UpperLeg).*([LR])$/.exec(m.skeleton.bones[si.getComponent(i,k)]?.name??'');if(!leg)continue;
        m.getVertexPosition(i,p).applyMatrix4(m.matrixWorld);n++;const side=leg[2] as 'L'|'R';out[side]=Math.min(out[side],p.y);
      }
    });
    assert.ok(n>200,'legs measured');return [out.L,out.R];
  };
  for(const y of lowest('stargaze'))assert.ok(Math.abs(y-up)<.06,`a leg lies on the thing, not through it: ${y}`);
  for(const y of lowest('situps'))assert.ok(y>-.02&&y<.12,`the feet stand on the ground: ${y}`);
  views.clear();setHumanGround(null);
});

test('whoever gets onto a raised thing or off it, tall or short, swings close over it: the hips no hand above it, the legs not through its edge',async()=>{
  setHumanGround(()=>0);const p=new THREE.Vector3();
  for(const tall of [1.5,1.75,2]){
    const views=new HumanViews();views.setTemplates([await template(tall)]);
    // a gym bench, a bed, a bunk, a hammock and a bathtub as their entries have them: height, half width, where one stands beside it, m; in the hammock the shortest legs brush the cloth, and into the tub they are lifted over its rim as high as ever (`lift`)
    for(const [up,half,off,most,least,lift=-.05] of [[.46,.2,.45,.07,-.01],[.5,.375,.675,.07,-.01],[.48,.505,.805,.07,-.01],[.8,.4,.7,.1,-.025],[.35,.37,.6,.13,-.01,.09]])for(const kind of ['lie','rise'] as const){
      let high=-Infinity,low=Infinity;const by:[number,number,number]=[1,0,off],on=kind==='lie',from=on?.65:0,to=on?1.7:.8;
      for(let age=from;age<=to+1e-9;age+=.05){
        const person:SampledHuman={id:'swing',p:on?[1,0,0]:by,yaw:on?0:Math.PI/2,walk:0,walkDist:0,activity:on?'lie':'idle',activityAge:age,...(on?{seatHeight:up}:{}),postureChange:{from:on?'idle':'lie',to:on?'lie':'idle',age},
          layGlide:{kind,key:`${kind}${up}`,age,up,by,lies:0,stand:{p:by,yaw:Math.PI/2},place:{p:[1,0,0],yaw:0}}};
        views.setFrame([person],5+age);views.render(1);let hips=Infinity;
        views.bodyObject('swing')!.traverse(o=>{
          const m=o as THREE.SkinnedMesh;if(!m.isSkinnedMesh||m.userData.bodyDraw)return;
          const pos=m.geometry.getAttribute('position'),si=m.geometry.getAttribute('skinIndex'),sw=m.geometry.getAttribute('skinWeight');if(!si||!sw)return;
          for(let i=0;i<pos.count;i++){
            let k=0;for(let j=1;j<4;j++)if(sw.getComponent(i,j)>sw.getComponent(i,k))k=j;
            const bone=m.skeleton.bones[si.getComponent(i,k)]?.name??'',shin=/^(Foot|Toe|LowerLeg)/.test(bone);if(!shin&&!/^(Hips|Abdomen|Torso|Body|Pelvis)/i.test(bone))continue;
            m.getVertexPosition(i,p).applyMatrix4(m.matrixWorld);if(Math.abs(p.z)>=half)continue;
            if(shin)low=Math.min(low,p.y-up);else hips=Math.min(hips,p.y-up);
          }
        });
        if(Number.isFinite(hips))high=Math.max(high,hips);
      }
      assert.ok(high>lift&&high<most,`${tall} m, ${kind}, ${up}: hips above the thing ${high}`);assert.ok(low>least&&low<1,`${tall} m, ${kind}, ${up}: legs over the thing ${low}`);
    }
    views.clear();
  }
  setHumanGround(null);
});

test('from plain lying into sit-ups or watching the sky and back the body goes from the one pose to the other, never folded over with its hips above its head',async()=>{
  const drawn=[await template()],fresh=()=>{const v=new HumanViews();v.setTemplates(drawn);return v;},p=new THREE.Vector3();setHumanGround(()=>0);
  type Pose={head:THREE.Vector3;hips:THREE.Vector3};
  const mean=(from:HumanViews,re:RegExp)=>{const sum=new THREE.Vector3();let n=0;
    from.bodyObject('over')!.traverse(o=>{const m=o as THREE.SkinnedMesh;if(!m.isSkinnedMesh||m.userData.bodyDraw)return;
      const pos=m.geometry.getAttribute('position'),si=m.geometry.getAttribute('skinIndex'),sw=m.geometry.getAttribute('skinWeight');if(!si||!sw)return;
      for(let i=0;i<pos.count;i++){let k=0;for(let j=1;j<4;j++)if(sw.getComponent(i,j)>sw.getComponent(i,k))k=j;
        if(!re.test(m.skeleton.bones[si.getComponent(i,k)]?.name??''))continue;m.getVertexPosition(i,p).applyMatrix4(m.matrixWorld);sum.add(p);n++;}});
    assert.ok(n>50,`${re} measured`);return sum.divideScalar(n);};
  let views=fresh();
  const pose=(time:number,up:number,does:Partial<SampledHuman>,on=views):Pose=>{
    on.setFrame([{id:'over',p:[1,0,0],yaw:0,walk:0,walkDist:0,...(up?{seatHeight:up}:{}),...does} as SampledHuman],time);on.render(1);return{head:mean(on,/^Head/),hips:mean(on,/^(Hips|Pelvis|Body|Abdomen)/)};};
  const drop=(q:Pose)=>q.head.y-q.hips.y,apart=(a:Pose,b:Pose)=>Math.max(a.head.distanceTo(b.head),a.hips.distanceTo(b.hips));
  // on the gym's bench, in the hammock and on the ground; left lying flat and at four moments of a sit-up
  for(const [up,act] of [[.46,'situps'],[.8,'stargaze'],[0,'stargaze']] as const)for(const [from,to] of [['lie',act],[act,'lie']])for(const at of [20,20.45,20.9,21.35]){
    views.clear();views=fresh();const left=pose(at,up,{activity:from,activityAge:4});let was=left;
    for(let k=0;k<=30;k++){
      const age=k/60,next=pose(at+age,up,{activity:to,activityAge:age+1}),now=pose(at+age,up,{activity:to,activityAge:age,prevActivity:from}),what=`${from} to ${to} on ${up} m, left at ${at}, after ${age.toFixed(2)} s`;
      assert.ok(drop(now)>=Math.min(drop(left),drop(next))-.03,`${what}: head ${drop(now).toFixed(2)} m over the hips, the two poses ${drop(left).toFixed(2)} and ${drop(next).toFixed(2)}`);
      assert.ok(now.hips.distanceTo(was.hips)<.06,`${what}: hips jump ${now.hips.distanceTo(was.hips).toFixed(3)} m`);was=now;
      if(age>.35)assert.ok(apart(now,next)<1e-4,`${what}: all the way there`);
    }
    // a page that opens in the middle of it draws the same
    const mid={activity:to,activityAge:.14,prevActivity:from},other=fresh();assert.ok(apart(pose(at+.14,up,mid),pose(at+.14,up,mid,other))<1e-4,`${from} to ${to}, opened in the middle`);other.clear();
    // broken off halfway, and back again: from as far as it had come
    const half=pose(at+.12,up,{activity:to,activityAge:.12,prevActivity:from}),back=pose(at+.121,up,{activity:from,activityAge:.001,prevActivity:to,prevActivityDuration:.12,prevActivityFrom:from});
    assert.ok(apart(half,back)<.03,`${from} to ${to} on ${up} m, left at ${at}, broken off: ${apart(half,back).toFixed(3)} m`);
  }
  views.clear();setHumanGround(null);
});
