// #10946: the presses that go to another scene while Broadcast runs: left and right, and a sideways flick over the picture.
import { editableEvent, SWIPE_MAX_MS, SWIPE_RATIO, swipeStep } from '../hud/presses.ts';

/** #10946: while Broadcast runs, left and right go to the scene before (-1) or after (1), in place of taking the camera; 0: the
 *  key is not Broadcast's. Not while something is typed, a dialog is open, a menu, a slider or a list has the focus (each has
 *  arrows of its own), or Build is open (`building`). `within`: the scene line itself, where the arrows count too. */
export function sceneKey(e:KeyboardEvent,doc:Pick<Document,'activeElement'|'querySelector'|'body'>,building:boolean,within='.scene-line'):-1|0|1 {
  if((e.code!=='ArrowLeft'&&e.code!=='ArrowRight')||e.ctrlKey||e.metaKey||e.altKey||e.shiftKey||building||editableEvent(e)||doc.querySelector('[aria-modal="true"],dialog[open]'))return 0;
  const a=doc.activeElement,own=!!a?.closest?.(within);
  if(a&&a!==doc.body&&!own&&(a.closest('[role=dialog],[role=radiogroup],[role=listbox],[role=menu],[role=slider],[role=tablist]')||!/^(CANVAS|BUTTON)$/.test(a.tagName)))return 0;
  return e.code==='ArrowRight'?1:-1;
}
/** Hears those keys before the cameras do (LiveWorld.tsx's hear them on the window too); held down, a key is one press,
 *  and none when it was down before the line came (that press was the camera's). */
export function onSceneKeys(step:(dir:1|-1)=>void,building:()=>boolean,win:Window=window):()=>void {
  const key=(e:KeyboardEvent)=>{const dir=sceneKey(e,win.document,building());if(!dir)return;e.preventDefault();e.stopImmediatePropagation();if(!e.repeat)step(dir);};
  win.addEventListener('keydown',key,{capture:true});return()=>win.removeEventListener('keydown',key,{capture:true});
}

/** #10946: this near the left and the right edge a swipe is the phone's own (back, forward), px. */
export const EDGE_PX = 24;
/** #10946: a sideways flick over the picture while Broadcast runs goes to the next scene. While one finger's move may still
 *  become a flick it is held back from the cameras (they take over at the first move); a slow or an upright drag and a
 *  second finger reach them as before. Returns what stops it. */
export function onSceneSwipe(step: (dir: 1 | -1) => void, win: Window = window): () => void {
  let from: { id: number; x: number; y: number; at: number } | null = null, held = false;
  const down = (e: PointerEvent) => {
    if (e.pointerType !== 'touch') return;
    held = !from && e.isPrimary && (e.target as Element | null)?.tagName === 'CANVAS' && e.clientX >= EDGE_PX && e.clientX <= win.innerWidth - EDGE_PX;
    from = held ? { id: e.pointerId, x: e.clientX, y: e.clientY, at: e.timeStamp } : null;
  };
  const move = (e: PointerEvent) => {
    if (!held || !from || e.pointerId !== from.id) return;
    const dx = e.clientX - from.x, dy = e.clientY - from.y;
    if (e.timeStamp - from.at > SWIPE_MAX_MS || (Math.hypot(dx, dy) > 12 && Math.abs(dx) < SWIPE_RATIO * Math.abs(dy))) { held = false; return; }
    e.stopImmediatePropagation();
  };
  const up = (e: PointerEvent) => {
    if (!from || e.pointerId !== from.id) return;
    const dir = held && e.type === 'pointerup' ? swipeStep(e.clientX - from.x, e.clientY - from.y, e.timeStamp - from.at) : 0;
    from = null; held = false; if (dir) step(dir);
  };
  const on: [string, (e: PointerEvent) => void][] = [['pointerdown', down], ['pointermove', move], ['pointerup', up], ['pointercancel', up]];
  for (const [name, f] of on) win.addEventListener(name, f as EventListener, { capture: true });
  return () => { for (const [name, f] of on) win.removeEventListener(name, f as EventListener, { capture: true }); };
}
