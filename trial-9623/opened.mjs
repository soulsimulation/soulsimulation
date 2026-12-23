// Opens the export as a copy, and has its test Soul find and walk to what the old world's creator made.
import { spawn, spawnSync } from 'node:child_process';
const [run, file, port] = process.argv.slice(2), t0 = Date.now();
const p = spawn('bash', [run, '--copy', file, '--port', port], { stdio: ['ignore', 'pipe', 'inherit'] });
let said = ''; p.stdout.on('data', (d) => { said += d; process.stdout.write(d); });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
while (!/^end /m.test(said)) { if (p.exitCode !== null) process.exit(1); await sleep(200); }
console.log(`up in ${(Date.now() - t0) / 1000} s`);
const dir = /^soul {2}(\S+)\/soul look/m.exec(said)?.[1];
const cli = (...a) => { const r = spawnSync(`${dir}/soul`, a, { encoding: 'utf8', timeout: 150_000 }); console.log('$', a.join(' ')); console.log((r.stdout + r.stderr).slice(0, 900)); return r.stdout; };
cli('act', 'life:join', '--wait'); cli('find', 'birdbath'); cli('find', 'Tea by the bath'); cli('find', 'bench by the bath');
const walked = /"phase":"done"/.test(cli('act', 'Bench by the bath', '--wait'));
p.kill('SIGINT'); await new Promise((r) => p.on('close', r));
process.exit(walked ? 0 : 1);
