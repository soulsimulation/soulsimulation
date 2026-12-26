// A branch's built page on the real world address (#9590): the document and the page's own files come from a local
// build through the browser's request interception; the world's stream, its replica and every model come from the real
// servers, as for any visitor. No local world, no server, no port. Pure parts first, so they can be tested.
import { existsSync, readFileSync, statSync } from 'node:fs';
import { extname, join, normalize, sep } from 'node:path';

const TYPES = { '.html': 'text/html; charset=utf-8', '.js': 'text/javascript; charset=utf-8', '.mjs': 'text/javascript; charset=utf-8', '.css': 'text/css; charset=utf-8', '.json': 'application/json', '.webmanifest': 'application/manifest+json',
  '.wasm': 'application/wasm', '.png': 'image/png', '.jpg': 'image/jpeg', '.jpeg': 'image/jpeg', '.webp': 'image/webp', '.svg': 'image/svg+xml', '.avif': 'image/avif', '.ktx2': 'image/ktx2', '.glb': 'model/gltf-binary', '.bin': 'application/octet-stream',
  '.woff2': 'font/woff2', '.woff': 'font/woff', '.ttf': 'font/ttf', '.mp3': 'audio/mpeg', '.ogg': 'audio/ogg', '.txt': 'text/plain; charset=utf-8', '.md': 'text/markdown; charset=utf-8' };
export const typeOf = (file) => TYPES[extname(file).toLowerCase()] ?? 'application/octet-stream';

/** What the server writes into the page it sends: every script at the top of <head>, before the page's own first tag. */
export function servedHead(liveHtml) {
  const m = /<head[^>]*>((?:\s*<script>[\s\S]*?<\/script>)*)/i.exec(liveHtml);
  return m ? m[1] : '';
}
/** The build's page with the served page's own facts (the world's config, its clock) and title. */
export function splicePage(builtHtml, liveHtml) {
  const head = servedHead(liveHtml);
  if (!/window\.__simConfig=/.test(head)) throw Error('the served page carries no world config: is this a world address?');
  if (!/<head[^>]*>/i.test(builtHtml)) throw Error('the build has no index.html with a <head>');
  const title = /<title>[^<]*<\/title>/i.exec(liveHtml)?.[0], out = builtHtml.replace(/<head[^>]*>/i, (h) => h + head);
  return title ? out.replace(/<title>[^<]*<\/title>/i, () => title) : out;
}
/** The build's file for a request path on the world's origin, or null (then the request goes to the real server). */
export function buildFile(dist, pathname) {
  let p; try { p = decodeURIComponent(pathname); } catch { return null; }
  if (p.includes('\0')) return null;
  const file = normalize(join(dist, p));
  if (!file.startsWith(normalize(dist) + sep) || !existsSync(file) || !statSync(file).isFile()) return null;
  return file;
}

const fromSite = async (route) => { const r = await route.fetch(); return { status: r.status(), headers: r.headers(), body: await r.body() }; };
/** Serves `dist` for the world page at `world` in this browser context. The answer counts what came from where. `ask` gets the page the site
 *  sends and `clock` goes before each worker's script: both for a kept world (kept.mjs). */
export async function serveBuild(context, { world, dist, ask = fromSite, clock = '' }) {
  const page = new URL(world), html = readFileSync(join(dist, 'index.html'), 'utf8'), stats = { fromBuild: 0, fromSite: [] };
  await context.route((u) => u.origin === page.origin, async (route) => {
    const req = route.request(), url = new URL(req.url());
    if (req.method() !== 'GET') return route.fallback();
    if (req.resourceType() === 'document' && url.pathname === page.pathname) {
      const live = await ask(route), headers = { ...live.headers };
      if (live.status !== 200) return route.fulfill(live);
      for (const k of ['content-length', 'content-encoding', 'etag', 'last-modified']) delete headers[k];
      stats.fromBuild++;
      return route.fulfill({ status: 200, headers, body: splicePage(html, live.body.toString('utf8')) });
    }
    const file = buildFile(dist, url.pathname);
    if (file) { stats.fromBuild++; return route.fulfill({ status: 200, contentType: typeOf(file), headers: { 'cache-control': 'no-store' }, body: clock && /worker[^/]*\.js$/i.test(file) ? clock + readFileSync(file, 'utf8') : readFileSync(file) }); }
    if (url.pathname.startsWith('/assets/')) stats.fromSite.push(url.pathname);   // a file the build should hold: named in the run's report
    return route.fallback();   // on to a kept world, else to the site
  });
  return stats;
}
