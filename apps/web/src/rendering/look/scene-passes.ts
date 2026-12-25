// Where the look's screen passes plug in (#9616): registerLookPass in registry.ts; index.ts has an example.
//
// While a pass wants to run, WorldLook.ts draws the scene into a half-float target. The materials go on writing what the
// screen shows, tone curve and encoding included: fog, colour grade, see-through things, sprites and labels are all mixed
// in those units, so they look as they did, and an edge is smoothed between shown colours, so a lamp has no jagged rim.
// Half-float keeps what 8 bits round away, and the curve is undone here (`lookScene`), so a pass works on light. Light a
// pass adds goes through the curve once, at the end; where it adds nothing the drawn colour passes through untouched.
//
// Shade needs to know how much of a pixel's light came from the sky and from bounces. Opaque lit materials write the rest,
// 1 minus that share, into alpha, which nothing else reads there; whatever knows nothing of it writes 1, "nothing to
// darken", a see-through thing drawn over it covers the share as it covers the colour, and glow by as much as it is bright. That spares the scene a second
// time through its triangles for a depth drawn first, and the materials a texture lookup each, and it is as exact: the
// map belongs to this same frame, and direct sun is left alone. Alpha above 1 says that the pixel shows a light itself, or its
// mirror image, and by how much more than white can say (groups/bloom.ts writes and reads that); for shade it is 1.
import * as THREE from 'three';
import type { SceneDrawn, SceneFinish } from '../WorldLook.ts';
import { UNDO_TONE } from './inside-mirror.ts';
import { insertShaderText, lookWarn } from './material-hooks.ts';
import { lookPasses, registerLookPatch, type LookFrameContext, type LookPass, type LookPassContext, type LookShader } from './registry.ts';
import type { LookRecord } from './record.ts';
import type { LookTier } from './tiered.ts';

const VERT = 'varying vec2 vUv;\nvoid main() { vUv = uv; gl_Position = vec4( position.xy, 0.0, 1.0 ); }';
/** What a pass's fragment shader can call. `uv` is 0..1 over the picture, distances are metres, y is up in the world. */
export const SCENE_GLSL = /* glsl */`
varying vec2 vUv;
uniform highp sampler2D tLookColour, tLookDepth;
uniform mat4 uLookProjection, uLookUnproject, uLookToWorld;
uniform vec2 uLookSize; uniform float uLookExposure, uLookCurve;
// the pixel under uv. The middle of a smaller map's pixel lies on the line between two of these: always the later one, or
// rounding would take now one and now the other, and draw a faint grid
ivec2 lookPixel( vec2 uv ) { return ivec2( clamp( uv * uLookSize + 0.01, vec2( 0.0 ), uLookSize - 0.5 ) ); }
// its depth, 0..1; 1: sky
float lookDepth( vec2 uv ) { return texelFetch( tLookDepth, lookPixel( uv ), 0 ).x; }
bool lookIsSky( float depth ) { return depth >= 0.9999999; }
// from the eye, z towards it (so in front is negative); at that pixel's own centre, or flat ground shades itself in stripes
vec3 lookView( vec2 uv, float depth ) {
	vec2 at = ( vec2( lookPixel( uv ) ) + 0.5 ) / uLookSize;
	vec4 v = uLookUnproject * vec4( vec3( at, depth ) * 2.0 - 1.0, 1.0 ); return v.xyz / v.w;
}
vec3 lookView( vec2 uv ) { return lookView( uv, lookDepth( uv ) ); }
vec3 lookWorld( vec3 view ) { return ( uLookToWorld * vec4( view, 1.0 ) ).xyz; }
// where a point from lookView stands on the picture
vec2 lookOnScreen( vec3 view ) { vec4 c = uLookProjection * vec4( view, 1.0 ); return c.xy / c.w * 0.5 + 0.5; }
// the drawn triangle's own side, towards the eye, in view space; taken from the nearer neighbour each way, in the outermost
// row and column from the one inside: there is no other
vec3 lookNormal( vec2 uv, vec3 at ) {
	vec2 px = 1.0 / uLookSize;
	vec3 r = lookView( uv + vec2( px.x, 0.0 ) ) - at, l = at - lookView( uv - vec2( px.x, 0.0 ) );
	vec3 u = lookView( uv + vec2( 0.0, px.y ) ) - at, d = at - lookView( uv - vec2( 0.0, px.y ) );
	ivec2 p = lookPixel( uv ), last = ivec2( uLookSize ) - 1;
	bool right = p.x == 0 || p.x < last.x && abs( r.z ) < abs( l.z ), above = p.y == 0 || p.y < last.y && abs( u.z ) < abs( d.z );
	return normalize( cross( right ? r : l, above ? u : d ) );
}
${UNDO_TONE}
vec3 lookToe( vec3 c ) { float least = min( c.r, min( c.g, c.b ) ); return c - ( least < 0.08 ? least - 6.25 * least * least : 0.04 ); }
// light as a material's outgoingLight has it, from a colour as the screen shows it. The brightest it tells apart is about
// 3.4 times white with the 'neutral' curve and 1.6 times with the page's; 'agx' is not undone
vec3 lookToLight( vec3 shown ) {
	shown = clamp( shown, 0.0, 1.0 );
	vec3 c = mix( shown / 12.92, pow( ( shown + 0.055 ) / 1.055, vec3( 2.4 ) ), step( 0.04045, shown ) );
	if ( uLookCurve > 1.5 ) c = undoToe( undoNeutral( c ), 0.04 );
	else if ( uLookCurve > 0.5 ) c = min( c, vec3( 0.8 ) ) - 0.2 * log( 1.0 - min( max( c - 0.8, 0.0 ) / 0.2, 0.98 ) );
	return c / uLookExposure;
}
vec3 lookToScreen( vec3 light ) {
	vec3 c = max( light, 0.0 ) * uLookExposure;
	if ( uLookCurve > 1.5 ) {
		c = lookToe( c ); float peak = max( c.r, max( c.g, c.b ) );
		if ( peak >= 0.76 ) { float now = 1.0 - 0.0576 / ( peak - 0.52 ); c = mix( c * now / peak, vec3( now ), 1.0 - 1.0 / ( 0.15 * ( peak - now ) + 1.0 ) ); }
	} else if ( uLookCurve > 0.5 ) c = min( c, vec3( 0.8 ) ) + 0.2 * ( 1.0 - exp( - max( c - 0.8, 0.0 ) / 0.2 ) );
	c = clamp( c, 0.0, 1.0 );
	return mix( c * 12.92, 1.055 * pow( c, vec3( 0.41666 ) ) - 0.055, step( 0.0031308, c ) );
}
// rgb: the colour drawn at uv as the screen would show it; a: 1 minus the share of it that is sky and bounced light
vec4 lookShown( vec2 uv ) { vec4 c = texture2D( tLookColour, uv ); return any( isnan( c ) ) || any( isinf( c ) ) ? vec4( 0.0, 0.0, 0.0, 1.0 ) : clamp( c, 0.0, 1.0 ); }
// the light drawn at uv
vec3 lookScene( vec2 uv ) { return lookToLight( lookShown( uv ).rgb ); }
`;
/** A full-screen material for a pass: `main` may call all of SCENE_GLSL. Give it `ctx.uniforms` in `start`, or here. */
export const passMaterial = (fragment: string, uniforms: Record<string, THREE.IUniform>) => new THREE.ShaderMaterial({ vertexShader: VERT, fragmentShader: SCENE_GLSL + fragment, uniforms, blending: THREE.NoBlending, depthTest: false, depthWrite: false, toneMapped: false });

/** The end of the frame for these maps, in order. Each entry is what the shader text depends on. */
function finishText(maps: readonly { gives: LookPass['gives']; depth: boolean }[], contact: boolean): string {
  const read = maps.map((m, i) => m.depth ? `lookEnlarge( tMap${i}, uMap${i} )` : `texture2D( tMap${i}, vUv )`);
  const of = (gives: LookPass['gives'], line: (value: string) => string) => maps.map((m, i) => m.gives === gives ? `\t${line(read[i])}\n` : '').join('');
  return /* glsl */`
${maps.map((_, i) => `uniform sampler2D tMap${i}; uniform vec2 uMap${i};`).join('\n')}
${contact ? 'uniform sampler2D tContact; uniform float uContact;' : ''}
float lookAway;
vec4 lookEnlarge( sampler2D map, vec2 size ) {
	vec2 at = vUv * size - 0.5, base = floor( at ), f = at - base; vec4 sum = vec4( 0.0 ); float weight = 0.0;
	for ( int j = 0; j < 2; j ++ ) for ( int i = 0; i < 2; i ++ ) {
		vec2 uv = ( clamp( base + vec2( i, j ), vec2( 0.0 ), size - 1.0 ) + 0.5 ) / size;
		float away = -lookView( uv ).z, w = ( i == 0 ? 1.0 - f.x : f.x ) * ( j == 0 ? 1.0 - f.y : f.y ) + 1e-3;
		w /= 1e-3 + abs( away - lookAway ) / lookAway;
		sum += texture2D( map, uv ) * w; weight += w;
	}
	return sum / weight;
}
void main() {
	vec4 drawn = lookShown( vUv ); vec3 shown = drawn.rgb;
	${contact ? 'shown *= mix( 1.0, texture2D( tContact, vUv ).r, uContact );' : ''}
	${maps.some((m) => m.depth) ? 'lookAway = -lookView( vUv ).z;' : ''}
	${maps.length ? `vec3 left = vec3( 1.0 ), add = vec3( 0.0 ); float through = 1.0; vec4 over;
${of('shade', (v) => `left = min( left, ${v}.rgb );`)}	left = 1.0 - ( 1.0 - drawn.a ) * ( 1.0 - clamp( left, 0.0, 1.0 ) );
${of('light', (v) => `over = ${v}; add = add * over.a + over.rgb; through *= over.a;`)}	left *= through;
	if ( min( left.r, min( left.g, left.b ) ) < 0.9995 || max( add.r, max( add.g, add.b ) ) * uLookExposure > 2e-5 ) { // most pixels are left alone, and the curve costs
		vec3 light = lookToLight( shown ), was = lookToScreen( light );
		shown += lookToScreen( light * left + add ) - was;
	}` : ''}
	// the canvas has 8 bits: less than one step of fixed, even grain, another in each colour, so that no gradient shows its steps
	vec3 grain = fract( 52.9829189 * fract( dot( gl_FragCoord.xy, vec2( 0.06711056, 0.00583715 ) ) ) + vec3( 0.0, 0.333, 0.667 ) );
	gl_FragColor = vec4( shown + ( grain - 0.5 ) / 255.0, 1.0 );
}`;
}

/** 1 only while the scene is drawn into the look's own target: elsewhere alpha keeps its usual meaning. */
const share = { value: 0 };
const anyWanted = (record: LookRecord, tier: LookTier, gives?: LookPass['gives']) => tier === 'full' && lookPasses().some((p) => (!gives || p.gives === gives) && p.wants(record, tier));
const shadeWanted = (record: LookRecord, tier: LookTier) => anyWanted(record, tier, 'shade');
registerLookPatch({
  id: 'sky-share', order: 950, uniforms: { uLookShare: share },
  applies: (m, _object, record, tier) => (['isMeshStandardMaterial', 'isMeshLambertMaterial', 'isMeshPhongMaterial', 'isMeshToonMaterial'] as const).some((k) => k in m)
    && !m.transparent && !m.alphaToCoverage && m.blending === THREE.NormalBlending && !((m as THREE.MeshPhysicalMaterial).transmission > 0) && shadeWanted(record, tier),
  patch: (shader) => insertShaderText(shader, 'fragmentShader', '#include <common>', 'uniform float uLookShare;')
    && insertShaderText(shader, 'fragmentShader', '#include <fog_fragment>', 'vec3 lookBefore = gl_FragColor.rgb;', 'before')
    && insertShaderText(shader, 'fragmentShader', '#include <dithering_fragment>', /* glsl */`if ( uLookShare > 0.0 ) {
	const vec3 lookWeigh = vec3( 0.2126, 0.7152, 0.0722 );
	float lookPart = clamp( dot( reflectedLight.indirectDiffuse + reflectedLight.indirectSpecular, lookWeigh ) / max( dot( outgoingLight, lookWeigh ), 1e-5 ), 0.0, 1.0 );
	#ifdef USE_FOG
	float lookOwn = ( 1.0 - fogFactor ) * dot( lookBefore, lookWeigh ); lookPart *= lookOwn / max( lookOwn + fogFactor * dot( fogColor, lookWeigh ), 1e-4 );
	#endif
	gl_FragColor.a = 1.0 - lookPart;
}`),
});

// A canvas takes no colour below 0 or above 1; a half-float target takes them all, and then blends with them. So every
// material's last word is what the canvas would have made of it.
const MAIN = /void\s+main\s*\(\s*(?:void)?\s*\)/;
/** Only a shader that names three's own output can be ended this way; another is left as it is. */
const canEnd = (text: string) => MAIN.test(text) && /gl_FragColor|<opaque_fragment>/.test(text);
/** Put `text` behind everything the shader does, wherever it returns. */
export const endWith = (shader: LookShader, name: string, text: string) => { shader.fragmentShader = `${shader.fragmentShader.replace(MAIN, `void ${name}()`)}\nvoid main() { ${name}(); ${text} }\n`; };
registerLookPatch({
  id: 'canvas-range', order: 990,
  applies: (_material, _object, record, tier) => anyWanted(record, tier),
  patch: (shader) => { if (canEnd(shader.fragmentShader)) endWith(shader, 'lookDrawn', 'gl_FragColor = clamp( gl_FragColor, 0.0, 1.0 );'); },
});
// Glow adds light to what it lies on: the share there gets smaller by as much as the glow is bright, and stays where a
// halo's disc is dark. `glows`: which kind a material was, for the next time it is asked.
const glows = new WeakMap<THREE.Material, 'byAlpha' | 'plain'>();
function glowOf(m: THREE.Material): 'byAlpha' | 'plain' | null {
  const own = m as THREE.ShaderMaterial, had = glows.get(m); if (had) return had;
  if (own.isShaderMaterial && !canEnd(own.fragmentShader)) return null;
  if (m.blending === THREE.AdditiveBlending) return m.premultipliedAlpha ? 'plain' : 'byAlpha';
  return m.blending === THREE.CustomBlending && m.blendSrcAlpha === null && m.blendSrc === THREE.OneFactor && (m.blendDst === THREE.OneFactor || m.blendDst === THREE.OneMinusSrcColorFactor) ? 'plain' : null;
}
for (const kind of ['byAlpha', 'plain'] as const) registerLookPatch({
  id: `glow-share-${kind}`, order: 991, uniforms: { uLookShare: share },
  applies: (m, _object, record, tier) => anyWanted(record, tier) && glowOf(m) === kind,
  patch: (shader) => {
    endWith(shader, 'lookGlow', `${kind === 'byAlpha' ? 'gl_FragColor.rgb *= gl_FragColor.a; ' : ''}gl_FragColor.a = uLookShare * max( gl_FragColor.r, max( gl_FragColor.g, gl_FragColor.b ) );`);
    shader.fragmentShader = `uniform float uLookShare;\n${shader.fragmentShader}`;
  },
  enter: (m) => {
    const { blending, blendSrc, blendDst, blendEquation, blendSrcAlpha, blendDstAlpha } = m;
    glows.set(m, kind);
    if (blending === THREE.AdditiveBlending) Object.assign(m, { blending: THREE.CustomBlending, blendEquation: THREE.AddEquation, blendSrc: THREE.OneFactor, blendDst: THREE.OneFactor });
    m.blendSrcAlpha = THREE.OneFactor; m.blendDstAlpha = THREE.OneMinusSrcAlphaFactor;
    return () => { glows.delete(m); Object.assign(m, { blending, blendSrc, blendDst, blendEquation, blendSrcAlpha, blendDstAlpha }); };
  },
});

const one = (...rgba: number[]) => { const t = new THREE.DataTexture(new Uint8Array(rgba), 1, 1); t.needsUpdate = true; return t; };
/** No shade: all light is left. No light: none is added, and all of what is behind comes through. */
const NOTHING: Record<LookPass['gives'], THREE.Texture> = { shade: one(255, 255, 255, 255), light: one(0, 0, 0, 255) };

type Running = { pass: LookPass; undo: (() => void) | void };
/** The passes of one live view. */
export class ScenePasses implements SceneFinish {
  ownContact = false;
  /** Passes left out for now, by id (level.ts). A map that says "nothing" stands where such a pass had its own, so that the end
   *  of the frame keeps its program: another takes some 50 ms to build, in full view. */
  without: ReadonlySet<string> = new Set();
  /** What each pass last gave, as the end of the frame reads it. */
  private readonly gave = new Map<string, { gives: LookPass['gives']; depth: boolean }>();
  private wanted: readonly LookPass[] = [];
  private readonly running = new Map<string, Running>();
  private readonly dropped = new Set<LookPass>();
  private readonly targets = new Map<string, THREE.WebGLRenderTarget>();
  private readonly quad = new THREE.Mesh(new THREE.BufferGeometry().setAttribute('position', new THREE.Float32BufferAttribute([-1, -1, 0, 3, -1, 0, -1, 3, 0], 3)).setAttribute('uv', new THREE.Float32BufferAttribute([0, 0, 2, 0, 0, 2], 2)));
  private readonly flat = new THREE.Scene();
  private readonly eye = new THREE.Camera();
  /** The end of the frame, one for each set of maps there has been: a pass may have nothing to give for a while, and a program takes some 50 ms to build. */
  private readonly ends = new Map<string, THREE.ShaderMaterial>();
  private now: LookFrameContext | null = null;
  private readonly size = new THREE.Vector2();
  readonly uniforms = {
    tLookColour: { value: null as THREE.Texture | null }, tLookDepth: { value: null as THREE.Texture | null },
    uLookProjection: { value: new THREE.Matrix4() }, uLookUnproject: { value: new THREE.Matrix4() }, uLookToWorld: { value: new THREE.Matrix4() },
    uLookSize: { value: this.size }, uLookExposure: { value: 1 }, uLookCurve: { value: 0 },
  };
  constructor() { this.quad.frustumCulled = false; this.flat.add(this.quad); }

  /** Which passes run from now on; true: some do. */
  choose(record: LookRecord, tier: LookTier): boolean {
    this.wanted = tier !== 'full' ? [] : lookPasses().filter((p) => { try { return !this.dropped.has(p) && p.wants(record, tier); } catch (e) { lookWarn(p.id, e); return false; } });
    for (const [id, r] of this.running) if (!this.wanted.includes(r.pass)) this.stop(id, r);
    this.contactOwned();
    if (!this.wanted.length) this.free();
    return this.wanted.length > 0;
  }
  private contactOwned() { this.ownContact = this.wanted.some((p) => p.ownContact && !this.dropped.has(p)); }
  /** What the frame features were told: the passes of the same frame are told the same. */
  frame(now: LookFrameContext) { this.now = now; }
  begin() { share.value = 1; }
  end() { share.value = 0; }

  finish({ renderer, camera, target, output, contact, strength }: SceneDrawn): boolean {
    if (!this.now) return false;
    const u = this.uniforms, { tone } = this.now.record;
    u.tLookColour.value = target.texture; u.tLookDepth.value = target.depthTexture;
    u.uLookProjection.value.copy(camera.projectionMatrix); u.uLookUnproject.value.copy(camera.projectionMatrixInverse); u.uLookToWorld.value.copy(camera.matrixWorld);
    this.size.set(target.width, target.height); u.uLookExposure.value = Math.max(renderer.toneMappingExposure, 1e-4);
    u.uLookCurve.value = tone.curve === 'neutral' ? 2 : tone.curve === 'page' ? 1 : 0;
    const ctx: LookPassContext = { ...this.now, renderer, camera, width: target.width, height: target.height, uniforms: u,
      map: (name, scale, options) => this.map(name, scale, options), fill: (material, to) => this.fill(renderer, material, to) };
    const maps: { gives: LookPass['gives']; depth: boolean; map: THREE.Texture }[] = [];
    for (const pass of this.wanted) {
      if (this.dropped.has(pass)) continue;
      if (this.without.has(pass.id)) { const had = this.gave.get(pass.id); if (had) maps.push({ ...had, map: NOTHING[had.gives] }); continue; }
      let r = this.running.get(pass.id);
      try {
        if (!r) { this.running.set(pass.id, r = { pass, undo: undefined }); ctx.changed = true; r.undo = pass.start?.(ctx); }
        const map = pass.draw(ctx), image = map?.image as { width: number } | undefined;
        if (map) { const mine = { gives: pass.gives, depth: pass.enlarge !== 'smooth' && image!.width < target.width }; this.gave.set(pass.id, mine); maps.push({ ...mine, map }); } else this.gave.delete(pass.id);
      } catch (e) { lookWarn(pass.id, e); this.dropped.add(pass); if (r) this.stop(pass.id, r); this.contactOwned(); }
      ctx.changed = this.now.changed;
    }
    const material = this.material(maps, contact !== null), own = material.uniforms;
    maps.forEach(({ map }, i) => { const { width, height } = map.image as { width: number; height: number }; own[`tMap${i}`].value = map; (own[`uMap${i}`].value as THREE.Vector2).set(width, height); });
    if (contact) { own.tContact.value = contact; own.uContact.value = strength; }
    this.fill(renderer, material, output);
    return true;
  }
  /** The look is off: nothing of the passes is kept. */
  stopAll() { this.wanted = []; for (const [id, r] of this.running) this.stop(id, r); this.free(); this.now = null; }
  dispose() { this.stopAll(); this.quad.geometry.dispose(); }

  private stop(id: string, r: Running) { this.running.delete(id); try { r.undo?.(); } catch (e) { lookWarn(id, e); } }
  private free() { this.gave.clear(); for (const t of this.targets.values()) t.dispose(); this.targets.clear(); for (const m of this.ends.values()) m.dispose(); this.ends.clear(); }
  private material(maps: readonly { gives: LookPass['gives']; depth: boolean }[], contact: boolean): THREE.ShaderMaterial {
    const key = `${contact}|${maps.map((m) => m.gives + m.depth).join()}`;
    let end = this.ends.get(key);
    if (!end) this.ends.set(key, end = passMaterial(finishText(maps, contact), { ...this.uniforms, tContact: { value: null }, uContact: { value: 0 },
      ...Object.fromEntries(maps.flatMap((_, i) => [[`tMap${i}`, { value: null }], [`uMap${i}`, { value: new THREE.Vector2() }]])) }));
    return end;
  }
  private map(name: string, scale: number, options: THREE.RenderTargetOptions = {}) {
    const width = Math.max(1, Math.round(this.size.x * scale)), height = Math.max(1, Math.round(this.size.y * scale));
    let t = this.targets.get(name);
    if (!t) this.targets.set(name, t = new THREE.WebGLRenderTarget(width, height, { type: THREE.HalfFloatType, depthBuffer: false, generateMipmaps: false, minFilter: THREE.LinearFilter, magFilter: THREE.LinearFilter, ...options }));
    else if (t.width !== width || t.height !== height) t.setSize(width, height);
    return t;
  }
  private fill(renderer: THREE.WebGLRenderer, material: THREE.ShaderMaterial, to: THREE.WebGLRenderTarget | null) {
    this.quad.material = material; renderer.setRenderTarget(to); renderer.render(this.flat, this.eye);
  }
}

/** Can this device draw a smoothed half-float picture? */
export function drawsHalfFloat(renderer: THREE.WebGLRenderer): boolean {
  if (!renderer.extensions.has('EXT_color_buffer_float') && !renderer.extensions.has('EXT_color_buffer_half_float')) return false;
  const gl = renderer.getContext() as WebGL2RenderingContext, samples = gl.getInternalformatParameter(gl.RENDERBUFFER, gl.RGBA16F, gl.SAMPLES) as Int32Array | null;
  return (samples?.[0] ?? 0) >= 4;
}
