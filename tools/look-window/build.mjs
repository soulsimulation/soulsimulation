// The page of "after": node build.mjs <worktree>   Nothing in the worktree is changed; three texts are changed while they are built.
import { realpathSync, renameSync, rmSync, writeFileSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import { join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { bloomOfLampsOnly, withSwitch } from './pure.mjs';
const wt = resolve(process.argv[2]), web = join(wt, 'apps/web'), out = fileURLToPath(new URL('./page', import.meta.url)), fresh = `${out}.new`, done = new Set();
const change = { '/apps/web/src/LiveWorld.tsx': withSwitch, '/rendering/look/groups/bloom.ts': bloomOfLampsOnly };
const plugin = { name: 'window', enforce: 'pre', transform(code, id) { const at = Object.keys(change).find((k) => id.replace(/\\/g, '/').endsWith(k)); if (!at) return null; done.add(at); return { code: change[at](code), map: null }; } };
process.env.SIM_ASSETS_CDN_ENABLED = '1'; delete process.env.BUILD_ID; process.chdir(web);
const vite = await import(pathToFileURL(join(realpathSync(join(web, 'node_modules/vite')), 'dist/node/index.js')).href);
await vite.build({ root: web, configFile: join(web, 'vite.config.ts'), logLevel: 'error', plugins: [plugin], build: { outDir: fresh, emptyOutDir: true } });
if (done.size !== 2) throw Error(`built without ${Object.keys(change).filter((k) => !done.has(k))}`);
const { LOOK_DEFAULTS } = await import(pathToFileURL(join(web, 'src/rendering/look/record.ts')).href); // the cost tool asks which values this build knows
writeFileSync(join(fresh, 'fields.json'), JSON.stringify(Object.fromEntries(Object.entries(LOOK_DEFAULTS).map(([g, f]) => [g, Object.keys(f)]))));
rmSync(out, { recursive: true, force: true }); renameSync(fresh, out);
let commit = 'a build without a repository'; try { commit = execFileSync('git', ['-c', 'gc.auto=0', '-c', 'maintenance.auto=false', 'log', '-1', '--format=%h %s'], { cwd: wt, encoding: 'utf8' }).trim(); } catch { /* only the files are here */ }
writeFileSync(fileURLToPath(new URL('./page.json', import.meta.url)), JSON.stringify({ commit, built: new Date().toISOString() }) + '\n'); console.log('built', commit);
