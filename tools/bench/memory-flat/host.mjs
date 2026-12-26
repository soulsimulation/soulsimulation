// The host agent (v2/tools/ops/host-agent/host.mjs) over one folder, for a memory run: its own verbs and server, with
// what needs root (its settings files) given instead. Places nothing.
//   node host.mjs <folder> <port> <key>     the folder holds worlds/, placement/status/, routes/worlds.json
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { REPO_ROOT } from '../../lib/paths.mjs';

const { server, verbs } = await import(pathToFileURL(join(REPO_ROOT, 'v2/tools/ops/host-agent/host.mjs')).href);
const [dir, port, key] = process.argv.slice(2);
const at = (p) => join(dir, p);
const config = { format: 'souls/placement/1', build: `1220${'0'.repeat(64)}`, worldsRoot: dir, templates: at('templates'), library: join(REPO_ROOT, 'v2/tools'),
  placement: at('placement'), backup: at('backup'), worldRoutes: at('routes/worlds.json'), routesOut: at('routes-out'), portFirst: 1024, portLast: 1024,
  directory: 'http://localhost:7310', originUpstream: 'http://localhost:7320' };
server(verbs(config, { machines: () => null, kind: async () => 'none' }), { key }).listen(Number(port), '127.0.0.1', () => console.log(`host: listening ${port}`));
