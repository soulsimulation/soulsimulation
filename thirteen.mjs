// TRIAL: what became of each of the 13, read from cargo's own output.
import { readFileSync } from 'node:fs';
const release = process.argv[2] === '--release';
const read = (f) => readFileSync(`/tmp/out/${f}.txt`, 'utf8');
const result = (out, name) => out.match(new RegExp(`^test ${name} \\.\\.\\. (.*)$`, 'm'))?.[1] ?? 'NOT RUN';
const block = (out, name) => out.split(/^---- /m).find((b) => b.startsWith(`${name} stdout`)) ?? '';
let bad = 0;
for (const line of readFileSync('../thirteen.txt', 'utf8').trim().split('\n')) {
  const [file, name, wanted] = line.split(' ');
  const out = read(file);
  const got = result(out, name);
  const said = block(out, name).match(/WORLDD_TEST_\w+ is read by a debug build's world only[^\n]*/)?.[0] ?? '';
  const right = release ? got === 'FAILED' && said.startsWith(`${wanted} `) : got === 'ok';
  if (!right) bad += 1;
  console.log(`${right ? 'as expected' : 'NOT EXPECTED'} | ${file} ${name} | ${got} | ${said}`);
}
for (const f of ['edit_served', 'carry_served', 'stage_restart', 'all-stage_restart']) {
  console.log(f, read(f).match(/^test result:.*$/m)?.[0] ?? 'NO RESULT');
}
const all = read('all-stage_restart');
for (const [, name, got] of all.matchAll(/^test (\S+) \.\.\. (\w+)/gm)) {
  const said = block(all, name).match(/WORLDD_TEST_\w+ is read/)?.[0] ?? '';
  if (got === 'FAILED' && !said) { bad += 1; console.log('FAILED WITHOUT NAMING A SWITCH', name, block(all, name).slice(0, 600)); }
  else console.log('  ', got, name, said);
}
process.exit(bad ? 1 : 0);
