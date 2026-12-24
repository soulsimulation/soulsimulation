// The workshop view of #9607: every surface painted by where the detail one sees comes from.
import { insertShaderText } from '../material-hooks.ts';
import type { LookShader } from '../registry.ts';

/** A map can say something about a pixel only while a pixel is not much smaller than one of its texels; below that the
 *  surface is a smear, unless the ceramic patch makes detail there. What is made lies over what is
 *  measured, so it counts first. `ceramicMade` exists only in a patched shader. */
export function patchSources(shader: LookShader): boolean {
  const made = shader.fragmentShader.includes('float ceramicMade') ? 'ceramicMade' : '0.0';
  return insertShaderText(shader, 'fragmentShader', '#include <dithering_fragment>', /* glsl */`{
	float sourceMeasured = 0.0;
#ifdef USE_MAP
	vec2 sourceTexels = vec2( textureSize( map, 0 ) ), sourceX = dFdx( vMapUv ) * sourceTexels, sourceY = dFdy( vMapUv ) * sourceTexels;
	sourceMeasured = smoothstep( 0.2, 0.7, sqrt( max( dot( sourceX, sourceX ), dot( sourceY, sourceY ) ) ) );
#endif
	float sourceLight = 0.35 + 0.65 * smoothstep( 0.0, 0.8, dot( gl_FragColor.rgb, vec3( 0.3, 0.6, 0.1 ) ) );
	vec3 sourceColour = mix( mix( vec3( 0.55 ), vec3( 0.12, 0.42, 0.95 ), sourceMeasured ), vec3( 1.0, 0.45, 0.08 ), ${made} );
	gl_FragColor.rgb = sourceColour * sourceLight;
}`);
}
