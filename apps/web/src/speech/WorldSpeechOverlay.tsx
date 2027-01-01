import {useCallback,type RefObject} from 'react';
import type {Souls} from '../souls/useSouls.ts';
import type {WorldViewerHandle,WorldViewerState} from '../world/WorldViewer.ts';
import {doingText} from '../places/place-names.ts';
import {DialogueDock} from './DialogueDock.tsx';
import type {DialogueEdgeMessage} from './dialogue-threads.ts';
/** Spectator dialogue (DLG2): edge `say` lines and conversation turns (spectators see every channel, doc 26 §10)
 * plus brain talk, threaded in the dialogue dock beside the scene. The dock is always mounted (hidden while
 * empty) so the viewer's inset measurement can keep the camera's composition clear of it. */
export function WorldSpeechOverlay({root,sim,state,active,handle,worldName}:{root:RefObject<HTMLDivElement|null>;sim:Souls;state:WorldViewerState|null;active:boolean;handle?:WorldViewerHandle|null;worldName:string}){
 const welcome=sim.conn.welcome,replica=sim.conn.replica;
 const nameOf=useCallback((id:string)=>replica.souls.get(id)?.name??'someone',[replica]);
 const poseOf=(id:string)=>{const s=replica.souls.get(id),p=s&&replica.entities[s.entityId]?.pose?.p;return p?[p[0],p[1],p[2]] as const:null;};
 const here=()=>state?.presentation==='history'?[]:[...replica.souls.values()].map(s=>{const state=s.body?.state,awake=!state||state==='awake';return {id:s.id,name:s.name,awake,doing:doingText(s.doing,(replica.entities[s.entityId] as {activity?:string}|undefined)?.activity,s.id)??''};});
 const entityOf=(id:string)=>replica.souls.get(id)?.entityId??null;
 const bodies=()=>state?.presentation==='history'?null:[...replica.souls.values()].map(s=>({id:s.id,name:s.name,entity:s.entityId,asleep:s.body?.state===undefined?undefined:s.body.state==='asleep'}));
 return <DialogueDock root={root} scope={welcome?JSON.stringify([welcome.worldId,welcome.epoch]):''} edge={sim.edge as unknown as readonly DialogueEdgeMessage[]|undefined} talk={sim.talk}
  state={state} active={active&&!!welcome} handle={handle??null} nameOf={nameOf} worldName={worldName} souls={replica.souls} here={here} poseOf={poseOf} entityOf={entityOf} bodies={bodies} stateOf={id=>(replica.entities[id] as {state?:Record<string,unknown>}|undefined)?.state??null}/>;
}
