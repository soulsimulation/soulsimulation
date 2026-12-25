// The page with its functions' names kept, for measuring only (never served to anybody): the same build without shortening, and so without the check on its size.
//   node named.mjs <folder>
import { createRequire } from 'node:module'; import { join, resolve } from 'node:path'; import { pathToFileURL } from 'node:url';
const web = join(import.meta.dirname, '../../apps/web'), out = resolve(process.argv[2]); process.chdir(web);
const { build, loadConfigFromFile } = await import(pathToFileURL(createRequire(join(web, 'package.json')).resolve('vite')).href), { config } = await loadConfigFromFile({ command: 'build', mode: 'production' }, join(web, 'vite.config.ts'));
config.plugins = config.plugins.flat(9).filter((p) => p?.name !== 'souls-check-chunks');
// and three says which shapes it sends to the card, when, and how long each took (window.__sent)
config.plugins.push({ name: 'sent', enforce: 'pre', transform(code, id) { if (!/three\.module\.js/.test(id)) return; let n = 0; const put = (from, to) => { if (code.includes(from)) { n++; code = code.replace(from, to); } };
  const note = (call) => `const __t = performance.now(); ${call} const __d = performance.now() - __t; if ( __d > 0.3 && globalThis.window ) { const path = []; for ( let o = object; o; o = o.parent ) path.unshift( ( o.name || o.type ) + ( o.userData?.entity ? ':' + o.userData.entity : '' ) ); let bytes = 0; const g = object.geometry; for ( const a of [ ...Object.values( g.attributes ), g.index, object.instanceMatrix ] ) bytes += a?.array?.byteLength ?? 0; ( window.__sent ??= [] ).push( [ __t, __d, path.slice( 1, 6 ).join( '/' ), bytes, object.count ?? 0 ] ); }`;
  put('geometries.update( buffergeometry );', `{ ${note('geometries.update( buffergeometry );')} }`); put('attributes.update( object.instanceMatrix, gl.ARRAY_BUFFER );', `{ ${note('attributes.update( object.instanceMatrix, gl.ARRAY_BUFFER );')} }`); console.log('three marked in', n, 'places'); return code; } });
await build({ ...config, configFile: false, root: web, logLevel: 'error', build: { ...config.build, minify: false, outDir: out, emptyOutDir: true } });
