// New Soul was opened: a new Soul will stand in this world soon, so the page can fetch what drawing one takes
// (WorldBodyModels `expect`). Kept, as the page may open with New Soul (#join) before its world is there to hear it.
let expected=false;const heard=new Set<()=>void>();
export const soulExpected=()=>{expected=true;for(const cb of heard)cb();heard.clear();};
/** Calls `cb` once, at once when New Soul was opened already. */
export function onSoulExpected(cb:()=>void,signal:AbortSignal){if(expected){cb();return;}heard.add(cb);signal.addEventListener('abort',()=>heard.delete(cb),{once:true});}
