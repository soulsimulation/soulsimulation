// The launcher's own fence (cutover.mjs) on a binding of two worlds, behind a page that carries its fields as the launcher writes them.
import { createServer } from 'node:http'; import { mkdirSync, writeFileSync } from 'node:fs';
const [, , tools, routes, client, slug] = process.argv, file = '/etc/souls/cutover-binding.json', data = '/srv/sim-worlds-data/production';
const { cutoverFence } = await import(`${tools}/world-launcher/cutover.mjs`);
const of = (s) => ({ oldWorldId: `${s}-1`, canonicalSlug: s, routesFile: routes, clientDir: client, staticDir: `${data}/${s}-static` });
mkdirSync(data, { recursive: true }); writeFileSync(file, JSON.stringify({ schema: 'souls/cutover-binding/2', worlds: [of('alpha'), of(slug)], streamOriginDefault: 'https://stream.soul.game' }, null, 2) + '\n', { mode: 0o640 });
const fence = cutoverFence({ file, log: console.log }), w = { slug, worldId: `${slug}-1` };
await fence.publish(w, async (path) => ({ status: 200, body: Buffer.from(path === '/v1/world/snapshot' ? '{"seq":1,"entities":[]}' : '{}') }));
createServer((q, r) => { let f = null; try { f = fence.v2Fields(w); } catch (e) { f = { error: String(e) }; } r.end(`<script>window.__simConfig=${JSON.stringify(f)}</script>`); }).listen(7398, '127.0.0.1');
