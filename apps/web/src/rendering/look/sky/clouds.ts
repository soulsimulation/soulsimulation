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
  float cover=uCloud.x,day=uCloud.w,low=1.0-smoothstep(.06,.4,uSunDir.y),closed=clamp(cover*2.5-1.0,0.0,1.0);
  vec2 q=d.xz/(d.y+.2)*1.5,p=q+uCloud.yz,away=normalize(d.xz+1e-5);
  // how much there has to be for a cloud: as much of the sky is covered as by the page's own
  float field=texture2D(uNoise,p*.15).r,wide=field*.4-max(1.1-1.34*cover,.06);
  // what shifts the rims, never by more than a part of their width: small heaps and soft threads, each turned against the last
  // (these two turns and sizes fit into the drift's own round of 2200, where it starts again from 0)
  const mat2 turn=mat2(.8,.6,-.6,.8);vec2 r=turn*p;
  vec4 near=texture2D(uCloudMap,r*.85+.37)-.5,fine=texture2D(uCloudMap,turn*r*2.25+.11)-.5;
  float heaps=near.g*.07+fine.g*.04,threads=near.a*.12+fine.a*.042;
  // the same place at its foot, half way up and at its top; r: with heaps on it, b: without
  vec2 rise=away*min(length(q)*.2,.42)*.2,at=p*.2;
  vec4 foot=texture2D(uCloudMap,at),middle=texture2D(uCloudMap,at+rise*.5);float peak=texture2D(uCloudMap,at+rise).r;
  // the foot fades out widely and is torn, the top is round and firmer
  vec3 a=smoothstep(vec3(-.06,-.02,.0),vec3(.24,.18,.15),vec3(foot.b*.45+foot.r*.15+threads,middle.r*.6+heaps*.8+threads*.4-.03,peak*.6+heaps-.09)+wide);
  // the light: is there less cloud a little nearer to the sun? A low sun reaches the rims alone
  vec4 before=texture2D(uCloudMap,at+rise*.5+uSunDir.xz/max(length(uSunDir.xz),1e-3)*.022,1.0);
  float lit=clamp(.62-.27*low+(middle.b-before.b)*(1.0+1.2*low)+(middle.r-before.r)*(1.3-.85*low)+heaps*(1.5-1.05*low),0.0,1.0);
  // the shade below: deeper under more cloud, in a few wide patches
  float patches=((foot.b-.5)*.55+(foot.r-.5)*.22+threads*.9)*closed+(field-.5)*.35+threads*.35;
  float thick=(1.0-exp(-max(foot.b*.6+wide+.04,0.0)*(7.0-3.0*closed)))*max(1.0-.34*closed+patches,0.0);
  thick=1.15*(1.0-exp(-1.7*thick));
  // the page's two cloud colours: between open sky its sunlit one is whiter under a high sun, and its shade takes some of the blue
  vec3 bright=mix(uCloudLit,vec3(dot(uCloudLit,vec3(.2126,.7152,.0722))),.7*day*(1.0-low)*(1.0-closed));
  vec3 dark=mix(mix(uCloudShade,bright,.2*(1.0-low)),uZenith,(.28+.1*low)*(1.0-.8*closed));bright*=1.07;
  vec3 below=mix(bright*.97,dark,min(thick+low*.25,1.05));
  vec3 side=mix(mix(dark,bright,.5-.35*low),bright,lit),top=mix(mix(dark,bright,.72-.4*low),bright*1.04,lit);
  // the foot is nearest; where it is open one sees the side, and behind that the top
  float c=1.0-(1.0-a.x)*(1.0-a.y)*(1.0-a.z),thin=max(1.0-thick*.8,0.0);
  vec3 cc=(below*a.x+(1.0-a.x)*(side*a.y+(1.0-a.y)*top*a.z))/max(c,1e-3);
  // light through thin cloud: beside the sun, along the evening's horizon, beside the moon
  cc+=uCloudLit*pow(max(dot(d,uSunDir),0.0),6.0)*.25*day*thin;
  cc+=uDusk.rgb*uDusk.w*pow(max(dot(away,normalize(uSun.xz+1e-5)),0.0),2.0)*thin*.45;
  cc+=vec3(.55,.6,.72)*uMoonLight.x*uMoonLight.y*uMoon.w*pow(max(dot(d,uMoon.xyz),0.0),10.0)*thin*.35;
  // thin veils between them, in fair weather
  float veil=.25*clamp(cover*4.0-.5,0.0,1.0)*(1.0-closed)*smoothstep(.12,.6,near.b*.75+fine.b*.25+threads*.6+(field-.5)*.9);
  veil=max(veil,.95*smoothstep(.76,1.0,cover)); // and no hole in a sky that is said to be covered
  float all=c+(1.0-c)*veil;
  cc=mix(mix(dark,bright,.72-.3*low),cc,c/max(all,1e-3));
  // the air before what is far away; they go out in it, not all at one height
  cc=mix(uHorizon,cc,smoothstep(-.02,.26,d.y));
  col=mix(col,cc,all*smoothstep(.0,.02,d.y)*smoothstep(.0,.12,d.y+(field-.5)*.05)*mix(mix(.55,.94,day),1.0,closed));
 }`;
/** An even sky shows the steps of 8 bits; a grain of one step hides them. */
const ENCODE = '#include <colorspace_fragment>', GRAIN = 'gl_FragColor.rgb+=(h(gl_FragCoord.xy*.017)-.5)/255.0;';
export function drawClouds(shader: LookShader): boolean {
  const text = shader.fragmentShader, a = text.indexOf(FROM), b = text.indexOf(TO, a); if (a < 0 || b < 0) return false;
  shader.fragmentShader = PARS + text.slice(0, a) + CLOUDS + text.slice(b + TO.length);
  return insertShaderText(shader, 'fragmentShader', ENCODE, GRAIN);
}
