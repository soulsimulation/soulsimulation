import {test} from 'node:test';
import assert from 'node:assert/strict';
import {hashOf} from '../../../../packages/engine-contract/src/hash.ts';
// The old engine's connected commons shore scenes, plain and with Eden's east/north ground extension, recorded once (#6404).
import recorded from '../fixtures/connected-shore-scenes.json' with {type:'json'};
import proposal from '../../../../worlds/eden/assets/fixtures/shore-dock-proposal.v1.json' with {type:'json'};
// WorldGeometry reads the page path at import; a node test has none.
(globalThis as {location?:unknown}).location??={pathname:'/w/eden/',search:'',hash:''};
/** The boat's layout as the old engine published it with a shore that had one. */
const BOAT_LAYOUT={contract:'native-boat-layout/1',boatId:'eden-boat-prototype',dockId:'eden-dock',nativeFrame:'base-centred-keel',authoredFrameOffset:[0,.4,0],boatDockPosition:[-4,-.3,7],bank:[4,.52,5],
 dock:{position:[-3,.5,5],size:[6,.2,2],topY:.7},ramp:{from:[4,.52,5],to:[0,.7,5],width:1.5},deckEntry:[-4,.7,5.5],connector:{from:[-4,.7,5.5],to:[-4,.5,6.75],width:.8},
 seats:{seat0:{root:[-.65,.8,0],yaw:Math.PI},seat1:{root:[.65,.8,0],yaw:0}}};
const {parseSceneInfo,oldBoatOf,oldLandFor,wantsOldLand}=await import('../ground/WorldGeometry.ts');
await oldLandFor(recorded.connected);  // as the page does before it reads such a layout

// The rules version a local Eden booted with APPLY_EDEN_EXPANSION_CHECKPOINT=1 publishes (#1518). Its shore
// metadata hash was on no list; its spatial projection was already the qualified east/north extension.
const CHECKPOINT_RULES='sim-mars/1+retained-shore/1+mars-engine/1+mars-assembly/3+activities/31+bodies/1+eg/1+crew-removal/1+commons/1+arrival-clearance/1+walk-block/1+souls-repair/1+cp/2+commons-kitchen/2+l/1+ss/1';
const spatial=(s:any)=>({bounds:s.bounds,levels:s.levels,surfaces:s.surfaces,obstacles:s.obstacles,links:s.links});
const connected=structuredClone(recorded.connected);
const expanded=structuredClone(recorded.expanded);
const accepts=(raw:any)=>{const info=parseSceneInfo(structuredClone(raw));assert.equal(info.shore?.profile,'connected-commons-shore/1');return info;};
const refuses=(raw:any,why:string)=>assert.throws(()=>parseSceneInfo(raw),/Unsupported connected commons shoreline capture/,why);

test('the producer captures are the qualified connected and east/north scenes',()=>{
 assert.equal(hashOf(spatial(connected.scene)),'fb9116a3d8f05b27d4f5358625859176a33f7543d8087bb7b27b209ef6f5a7ba');
 assert.equal(hashOf(spatial(expanded.scene)),'903c58c5bce3079c0ce50d1f722eca1cc969cd8744f00d3d1c965c8e82a414e1');
 accepts(connected);accepts(expanded);
});

test('a new rules suffix or static hash does not stop the client (#1518 L1, L2)',()=>{
 const live=structuredClone(expanded) as any;
 live.shore.rulesVersion=CHECKPOINT_RULES;live.shore.physicalBase.staticHash='5c26a0b865994f7ea3823de6897678b215351d16c59c0d8007b441c136028354';
 assert.equal(hashOf(live.shore),'1e05625e6e3916458cc1e03416207f105ecd6a1f14b46efbd0dca0ca03106e11');
 const info=accepts(live);assert.ok(info.scene!.surfaces.some(s=>s.id==='eden-north-ground'));
 const plain=structuredClone(connected) as any;plain.shore.rulesVersion=CHECKPOINT_RULES.replace('+eg/1','');accepts(plain);
});

test('unsupported connected captures are refused with the named reason (#1518 L4)',()=>{
 const cases:[string,any,(x:any)=>void][]=[
  ['terrain height',expanded,x=>{x.shore.terrain.heightMetres[3][20]+=.01;}],
  ['water bounds',expanded,x=>{x.shore.water.wetBoundsXZ[2]=-45;}],
  ['unknown campus',expanded,x=>{x.shore.physicalBase.campus='eden-commons-shore-elsewhere/1';}],
  ['expanded scene under the plain campus',expanded,x=>{x.shore.physicalBase.campus='eden-commons-shore/1';}],
  ['ground reaching the shore',expanded,x=>{const s=x.scene.surfaces.at(-1);s.obb.c[0]=-30;s.obb.half[0]=10;x.scene.bounds[0]=-62;}],
  ['raised extra surface',expanded,x=>{x.scene.surfaces.at(-1).y=.5;}],
  ['turned extra surface',expanded,x=>{x.scene.surfaces.at(-1).obb.yaw=.1;}],
  ['bounds wider than the grounds',expanded,x=>{x.scene.bounds[2]+=1;}],
  ['plain bounds widened',connected,x=>{x.scene.bounds[3]+=1;}],
  ['base obstacle changed',expanded,x=>{x.scene.obstacles[0].obb.c[0]+=.5;}],
  ['base surface removed',connected,x=>{x.scene.surfaces.shift();}],
 ];
 for(const [why,base,mutate] of cases){const raw=structuredClone(base);mutate(raw);refuses(raw,why);}
});

test('the boat of a shore that has one is made from the old land, and lies at its dock as recorded',()=>{
 assert.equal(oldBoatOf(undefined),undefined);assert.equal(oldBoatOf(accepts(connected).shore),undefined,'a shore without a boat');
 const make=oldBoatOf({metadata:{boat:{layout:BOAT_LAYOUT}},appearance:proposal} as unknown as Parameters<typeof oldBoatOf>[0])!,boat=make(),other=make();
 assert.notEqual(boat.group,other.group,'each set of people has its own');
 const state={boat:{contract:'boat-state/1',waterId:'eden-shore-water',frameOffsetY:.4,dockId:BOAT_LAYOUT.dockId,connectorOpen:true,phase:'docked',speed:0,passengers:{},pilotIds:['pilot']}},at=(p:readonly number[],s={})=>({p,yaw:0,state:s});
 const shown=boat.show({tick:0,entities:{[BOAT_LAYOUT.dockId]:at(BOAT_LAYOUT.dock.position),[BOAT_LAYOUT.boatId]:at(BOAT_LAYOUT.boatDockPosition,state)}} as unknown as Parameters<typeof boat.show>[0]);
 assert.deepEqual(shown,{dockDepicted:true,boatDepicted:true});assert.equal(boat.group.visible,true);
 boat.dispose();other.dispose();
});
