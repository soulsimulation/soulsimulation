import { MEAN_NOISE } from './mean-noise.ts';

/** `under` for a thing with no sill, eaves or other edge above it: no runs of rain. */
export const NO_EDGE = -1;
/** `tall` for what is a storey or more high, as a house's wall: damp and moss climb as far as they would anywhere. */
export const HOUSE_TALL = 1000;

/** #11531, #11553: the one look of everything that has stood outside for years, as text for a fragment shader (it brings `MEAN_NOISE` along).
 *
 *  `vec3 worn(vec3 colour, vec3 normal, vec2 along, float up, float tall, float under, float px, vec2 amount)`
 *  - `colour`  what the surface is painted, linear; the answer is what is left of it
 *  - `normal`  the face's direction in the WORLD, one long: what looks up holds dust and moss
 *  - `along`   metres along the wall and up it; for a thing of any shape `wornPlace` of the place in the thing itself, so nothing swims on what is carried
 *  - `up`      metres over the thing's own foot
 *  - `tall`    metres the thing is high (`HOUSE_TALL` for a wall): damp and moss stay in its lower part
 *  - `under`   metres below the edge over this place; `NO_EDGE` without one
 *  - `px`      metres a pixel covers here, the longer way
 *  - `amount`  worn and overgrown, each 0 to 1; (0, 0) gives `colour` back, bit for bit
 *
 *  What is finer than a pixel is its own mean, so nothing in it flickers and it has no edge at any distance. No derivative, no texture. */
export const WORN = /* glsl */`${MEAN_NOISE}
#ifndef WORN
#define WORN
vec2 wornPlace(vec3 p){return vec2(p.x+.7*p.z,p.y+.3*(p.z-p.x));} // one slanted plane: no seam on any side of a box or a drum
vec3 worn(vec3 colour,vec3 normal,vec2 along,float up,float tall,float under,float px,vec2 amount){
 if(amount.x<=0.&&amount.y<=0.)return colour;
 // each size of cloud lies turned another way, so no grid shows; on a small thing all of them are smaller
 float s=clamp(tall/1.2,.35,1.),pw=px/s;vec2 p=along/s;
 float big=oldNoise(p,vec2(1.7,1.1),pw),mid=oldNoise(mat2(.8,.6,-.6,.8)*p+31.,vec2(.43,.31),pw),small=oldNoise(mat2(.5,.866,-.866,.5)*p+7.,vec2(.09,.07),pw),m=.55*big+.3*mid+.15*small,flat_=smoothstep(.6,.95,normal.y);
 if(amount.x>0.){
  // damp drawn up from the ground, its upper edge ragged; dust splashed on the lowest hand's breadth and lying on what looks up
  float high=min(.12+.95*m,tall*(.2+.6*m)),damp=1.-smoothstep(high*.45,high+min(.1,.2*tall)+px,up),dust=1.-smoothstep(.04,.3+.25*mid,up*max(1.,.8/max(tall,.05)));
  vec3 c=mix(vec3(1.),vec3(.70,.71,.66),damp*.9*(1.-flat_));c=mix(c,vec3(1.02,.92,.78),dust*.45*(1.-flat_));
  // thin runs of rain, each of its own length, strongest at the edge they come from
  float thin=oldNoise(vec2(along.x,3.),vec2(.055,9.),px),lane=oldNoise(vec2(along.x,11.),vec2(.37,9.),px),far=smoothstep(.35,1.,px/.055);
  float run=mix(smoothstep(.52,.86,thin)*smoothstep(.25,.7,lane),.13,far),reach=.25+1.3*lane*lane;
  c*=1.-.5*run*(1.-smoothstep(reach*.15,reach,under))*smoothstep(-.01,.03,under);
  // what is handled and stands in the sun also fades in patches; a wall's paint does not
  float faded=.5*(1.-smoothstep(2.,3.,tall))*smoothstep(.3,.7,mix(big,mid,.5));colour=mix(colour,vec3(dot(colour,vec3(.3,.59,.11)))*vec3(1.12,1.08,1.),amount.x*faded);
  colour*=mix(vec3(1.),c,amount.x);colour=mix(colour,vec3(.33,.28,.21),amount.x*.55*flat_*(.5+big));
 }
 if(amount.y>0.){
  // moss and green: from the foot upwards, higher the more there is, and on what looks up; in patches whose edges widen into their mean far off
  float a=amount.y,climb=1.-up/max(min(1.9,.8*tall)*a,.001),seat=flat_*(1.6*a-.6),grown=clamp(max(climb,seat),-1.,1.),wide=mix(.17,.5,smoothstep(.35,1.,pw/.31));
  float moss=smoothstep(.5-wide,.5+wide,.5+.8*(grown-.35)+(.4*big+.4*mid+.2*small-.5))*smoothstep(0.,.15,a);
  vec3 green=mix(vec3(.060,.072,.030),vec3(.130,.142,.058),clamp(.5+.9*(big-.5)+.7*(small-.5),0.,1.));
  colour=mix(colour,green,moss*(.5+.38*a));
 }
 return colour;
}
#endif
`;

/** What an entity's `state.weathered` says ('60 20': worn and overgrown in percent), as `amount` for `worn`. Absent, undone ('') and anything else: none. */
export function wornAmount(weathered: unknown): [worn: number, overgrown: number] {
  const m = typeof weathered === 'string' ? /^(\d{1,3}) (\d{1,3})$/.exec(weathered) : null, a = m ? [Number(m[1]), Number(m[2])] : [];
  return m && a.every((v) => v <= 100) ? [a[0] / 100, a[1] / 100] : [0, 0];
}
