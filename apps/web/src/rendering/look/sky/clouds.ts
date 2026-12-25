// Clouds with light and body in the page's own sky (#10809), written over the flat ones of its dome (atmosphere/sky.ts). How
// much cloud there is, where it drifts and all its colours stay the page's; only its shape and the light on it are drawn anew.
//
// A cloud stands on its foot, so it is looked up at three heights over the same place: low on the sky the ray meets the
// heap behind the edge of the foot, which is what gives a side to it. Seven lookups in all, two more than the page's five.
import type * as THREE from 'three';
import { insertShaderText } from '../material-hooks.ts';
import type { LookShader } from '../registry.ts';

export const cloudUniforms = { uCloudMap: { value: null as THREE.Texture | null } };
const PARS = 'uniform sampler2D uCloudMap;\n';
/** The page's own block, from its first line to the one that lays it on the sky. */
const FROM = ' if(d.y>0.015){\n  vec2 p=d.xz/(d.y+.06)', TO = 'col=mix(col,cc,c*(.55+.45*cover));\n }';
const CLOUDS = /* glsl */` if(d.y>0.0&&uCloud.x>0.0){
  float cover=uCloud.x,day=uCloud.w,low=1.0-smoothstep(.06,.4,uSunDir.y);
  vec2 q=d.xz/(d.y+.13)*1.5,p=q+uCloud.yz,away=normalize(d.xz+1e-5);
  // where there are any: a wide field out of the page's own noise, which drifts as its clouds do
  float field=texture2D(uNoise,p*.15).r;
  // small heaps and threads, each turned against the last, so that no two sizes repeat together
  const mat2 turn=mat2(.83,.557,-.557,.83);vec2 r=turn*p;
  vec4 heaps=texture2D(uCloudMap,r*.83+.37)-.5,fine=texture2D(uCloudMap,turn*r*2.9+.11)-.5;
  float torn=heaps.g*.17+fine.g*.08+fine.a*.07;
  // the same place at its foot, half way up and at its top
  vec2 rise=away*min(length(q)*.17,.42)*.21,at=p*.21;
  vec3 body=vec3(texture2D(uCloudMap,at).r,texture2D(uCloudMap,at+rise*.5).r,texture2D(uCloudMap,at+rise).r);
  // how much there has to be for a cloud: as much of the sky is covered as by the page's own
  float need=.8-cover*(.15+.73*cover);
  vec3 deep=body*.6+field*.4-need+torn*vec3(.5,.8,1.0)-vec3(.0,.02,.07);
  vec3 a=smoothstep(vec3(0.0),vec3(.13,.12,.11),deep);
  // the light: is there less cloud a little nearer to the sun? A low sun reaches the rims alone
  float before=texture2D(uCloudMap,at+rise*.5+uSunDir.xz/max(length(uSunDir.xz),1e-3)*.027,1.5).r;
  float lit=clamp(.6-.25*low+(body.y-before)*(1.8+1.2*low)+torn*1.2,0.0,1.0);
  // the shade below: deeper under more cloud, a little uneven, and in a closed sky in wide patches
  float uneven=heaps.g*.16+fine.a*.12+(body.x-.5)*.55*clamp(cover*2.5-1.0,0.0,1.0);
  float thick=(1.0-exp(-max(deep.x,0.0)*8.5))*clamp(.97+uneven,0.0,1.12);
  // the page's two cloud colours: its sunlit one is whiter under a high sun, its shade takes some of the sky's blue
  vec3 bright=mix(uCloudLit,vec3(dot(uCloudLit,vec3(.2126,.7152,.0722))),.7*day*(1.0-low));
  vec3 dark=mix(mix(uCloudShade,bright,.2*(1.0-low)),uZenith,.3+.25*low);bright*=1.1;
  vec3 foot=mix(bright*.97,dark,min(thick+low*.25,1.1));
  vec3 side=mix(mix(dark,bright,.5-.35*low),bright,lit),top=mix(mix(dark,bright,.75-.4*low),bright*1.05,lit);
  // the foot is nearest; where it is open one sees the side, and behind that the top
  float c=1.0-(1.0-a.x)*(1.0-a.y)*(1.0-a.z);
  vec3 cc=(foot*a.x+(1.0-a.x)*(side*a.y+(1.0-a.y)*top*a.z))/max(c,1e-3);
  // light through thin cloud: beside the sun, along the evening's horizon, beside the moon
  float thin=max(1.0-thick*.8,0.0);
  cc+=uCloudLit*pow(max(dot(d,uSunDir),0.0),6.0)*.25*day*thin;
  cc+=uDusk.rgb*uDusk.w*pow(max(dot(away,normalize(uSun.xz+1e-5)),0.0),2.0)*thin*.45;
  cc+=vec3(.55,.6,.72)*uMoonLight.x*uMoonLight.y*uMoon.w*pow(max(dot(d,uMoon.xyz),0.0),10.0)*thin*.35;
  // the air before what is far away
  cc=mix(uHorizon,cc,smoothstep(-.02,.2,d.y));
  col=mix(col,cc,c*smoothstep(.0,.05,d.y)*mix(.55,.94,day));
 }`;
/** An even sky shows the steps of 8 bits; a grain of one step hides them. */
const ENCODE = '#include <colorspace_fragment>', GRAIN = 'gl_FragColor.rgb+=(h(gl_FragCoord.xy*.017)-.5)/255.0;';
export function drawClouds(shader: LookShader): boolean {
  const text = shader.fragmentShader, a = text.indexOf(FROM), b = text.indexOf(TO, a); if (a < 0 || b < 0) return false;
  shader.fragmentShader = PARS + text.slice(0, a) + CLOUDS + text.slice(b + TO.length);
  return insertShaderText(shader, 'fragmentShader', ENCODE, GRAIN);
}
