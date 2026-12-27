/** Shared Wave's weight comes from recorded activity time, including an early stop.
 * Unknown pre-take onset retains the historical full-weight pose. */
/** How long a wave counts after its end, s: longer than its arm takes down, so the idle turn that comes back is whole by then. */
export const WAVE_BLEND_SECONDS=2;
/** #11159: how long the arm takes up, and down, s: as people raise a hand to wave. The library's wave lasts 1.2 s; the hand is up
 *  for the rest of it. (It took all of WAVE_BLEND_SECONDS, and the hand stopped at the chest.) */
export const WAVE_RISE_SECONDS=.5;
const smooth=(x:number)=>{const k=Math.max(0,Math.min(1,x));return k*k*(3-2*k);};
export function waveWeight(age:number|undefined,released?:number,duration?:number){
 const attained=age===undefined?1:smooth(age/WAVE_RISE_SECONDS);
 return released===undefined?attained:(duration===undefined?1:smooth(duration/WAVE_RISE_SECONDS))*(1-smooth(released/WAVE_RISE_SECONDS));
}

/** The authored Wave raises and drops the whole arm very quickly. Its middle
 * band (.36–.72 of either shared rig's clip) keeps the hand raised and waving.
 * Traverse that band continuously, with zero speed at either end; no wrap cut. */
export function waveClipTime(worldSeconds:number,duration:number){
 return duration*(.54-.18*Math.cos(worldSeconds*2*Math.PI/3));
}

export type WaveSample={age?:number;released?:number;duration?:number};
/** Independent recorded wave tails overlap during rapid re-entry: as one wave's
 * arm sinks the next one's rises, and together they keep the hand up. Weighted
 * authored phase avoids switching poses abruptly as the incoming wave takes over.
 * The swing runs on the wave's own time, so the hand moves while it is up
 * whenever the wave began; on world time where its onset is not recorded. */
export function wavePose(samples:readonly WaveSample[],worldSeconds:number){
 let total=0,phase=0,sine=0;
 for(const s of samples){
  const w=waveWeight(s.age,s.released,s.duration);if(w<=0)continue;
  const clock=(s.released===undefined?s.age:s.duration)??worldSeconds-(s.released??0);
  total+=w;phase+=w*waveClipTime(clock,1);sine+=w*Math.sin(clock*7);
 }
 return {weight:Math.min(1,total),phase:total?phase/total:0,fallbackTime:total?Math.asin(Math.max(-1,Math.min(1,sine/total)))/7:0};
}
