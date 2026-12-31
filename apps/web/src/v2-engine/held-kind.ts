/** Lightweight bridge into the current world's existing canonical resolver; no definitions or second catalog. */
import type {StoredDef} from '@souls/world-compiler';
import type {HeldEntry} from '../../../../mars/viewer/app/engine-view/held-entry.ts';
/** What a thing in a hand is drawn as; `points`: those its kind names, its `grip`s among them (held-hold.ts). */
export type HeldKind = {def:StoredDef;points:Record<string,{role:string;at:[number,number,number]}>;state:Record<string,boolean|number|string|{value:number;per_s:number;set_us:number}>};
/** Whether a def is the box of a kind's bounds (creator-kinds.ts `kindDef`): its look has not come, or it has none. */
export const isBox=(def:StoredDef):boolean=>def.ref.endsWith('-box@1');
type Resolver = (entry:HeldEntry,resolvedDef?:(ref:string)=>StoredDef|undefined)=>HeldKind|null;
/** Every thing the stream has shown, by node: its record as the world sends it. */
type Records = () => ReadonlyMap<string,{origin?:string}>;
let current:Resolver|null=null, records:Records|null=null;
/** A stale world's cleanup cannot clear the replacement world's resolver. */
export function setHeldKindResolver(resolve:Resolver|null,seen:Records|null=null):()=>void {
  current=resolve;records=seen;
  return ()=>{if(current===resolve)current=records=null;};
}
export const streamRecords=()=>records?.()??null;
/** `resolvedDef`: a def the world's layer has, by its ref (else the library's). */
export const heldKindOf=(entry:HeldEntry,resolvedDef?:(ref:string)=>StoredDef|undefined):HeldKind|null=>current?.(entry,resolvedDef)??null;

/** Preserve the existing old-page entity identity for imported and native nodes (one implementation, shared). */
export {entityId} from './entity-id.ts';
