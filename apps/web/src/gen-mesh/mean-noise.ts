/** A noise that never shimmers, for the page's surface programs: what is finer than a pixel is its own mean. No texture; a sum of four hashes. A program may be given it twice. */
export const MEAN_NOISE = /* glsl */`
#ifndef MEAN_NOISE
#define MEAN_NOISE
// By place, which may be kilometres from the middle, so its cells repeat after 512 to stay exact; cell is its size in
// metres and px a pixel's (the longer of the place's two steps).
float oldHash(vec2 p){p=fract(mod(p,512.)*vec2(.1031,.1130));p+=dot(p,p.yx+33.33);return fract((p.x+p.y)*p.x*7.13+p.y);}
float oldNoise(vec2 at,vec2 cell,float px){vec2 p=at/cell,i=floor(p),f=fract(p);f=f*f*(3.-2.*f);
 float v=mix(mix(oldHash(i),oldHash(i+vec2(1.,0.)),f.x),mix(oldHash(i+vec2(0.,1.)),oldHash(i+vec2(1.,1.)),f.x),f.y);
 return mix(v,.5,smoothstep(.35,1.,px/min(cell.x,cell.y)));}
#endif
`;
