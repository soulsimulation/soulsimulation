// Bombay Beach taken off the list with the machine's own archive tool, where the installed supervisor is older than #9674 and
// does not know the one question `archive-state archive`. Only that question goes to a newer supervisor, the one a release
// staged and named by its hash; every check, lock, wait and message is the tool's own.
//   node archive.mjs <release folder>                    looks only, and prints the plan
//   node archive.mjs <release folder> --souls <n>        does it, <n> being the number the plan gave
import { spawn } from 'node:child_process';
import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { lstat, readFile } from 'node:fs/promises';
const OPS = '/usr/local/lib/souls/ops', WORLD = 'bombay-beach', [release, flag, n, more] = process.argv.slice(2);
const no = why => { console.error(`archive.mjs: ${why}`); process.exit(2); };
if (process.getuid() !== 0) no('as root');
if (!/^\/var\/lib\/souls\/releases\/[0-9a-f]{40}$/.test(release ?? '') || more !== undefined || (flag !== undefined && (flag !== '--souls' || !/^\d{1,6}$/.test(n ?? '')))) no('archive.mjs <release folder> [--souls <n>]');
const program = `${release}/launcher/supervisor`, s = await lstat(program), sha = createHash('sha256').update(await readFile(program)).digest('hex');
if (!s.isFile() || s.uid !== 0 || (s.mode & 0o022)) no('the newer supervisor is not a file only root writes');
const said = JSON.parse(await readFile(`${release}/launcher/files.json`, 'utf8')), row = (Array.isArray(said) ? said : said.files ?? said.artifacts).find(f => f.name === 'supervisor');
if (row?.hash !== `1220${sha}`) no('the newer supervisor is not the one its release names');
const { operator, state } = await import(`${OPS}/archive-world.mjs`), { readStoreSettings } = await import(`${OPS}/place-created-world.mjs`);
const config = JSON.parse(await readFile('/etc/souls/placement.json', 'utf8')), num = f => Number(execFileSync('/usr/bin/id', [f, 'souls'], { encoding: 'utf8' }));
const uid = num('-u'), gid = num('-g'); if (!(uid > 0 && gid > 0)) no('no souls account');
const KEYS = await readStoreSettings();
// as the tool's own `--as-souls` child: the souls account, the store's settings, ten seconds
const newer = args => new Promise((yes, not) => {
  const c = spawn(program, ['archive-state', ...args], { uid, gid, env: { PATH: '/usr/bin:/bin', WORLDS_ROOT: config.worldsRoot, SOULS_DIRECTORY: config.directory, ...KEYS }, stdio: ['ignore', 'pipe', 'pipe'], timeout: 10_000 });
  let out = '', err = ''; c.stdout.on('data', d => out += d); c.stderr.on('data', d => err += d); c.once('error', not);
  c.once('close', code => { if (code === 0) try { return yes(JSON.parse(out)); } catch {} not(Error(`newer-supervisor: exit ${code} ${err.trim().slice(0, 200)}`)); });
});
try {
  const args = ['archive', WORLD, ...(flag ? ['--confirm', WORLD, '--souls', n] : [])];
  console.log(JSON.stringify(await operator(config, args, { getState: (c, a) => a[0] === 'archive' ? newer(a) : state(c, a) })));
} catch (e) { console.error(JSON.stringify({ refused: e.message, ...e.more }, null, 2)); process.exitCode = 1; }
