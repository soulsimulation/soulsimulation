#!/usr/bin/env node
// The fake chat of a dry run (`rehearse.mjs` without --live): it stands where the real app would, on the same pipes
// (`first-day/agent.mjs` `liveSession`: `-p --input-format stream-json`), and no model runs. It reads its owner's
// line, looks at what its Soul is told of the event, then sends its cast's `stand_in` steps through the Soul's own
// client in its own home, each at its time, and reads what it was told once the event is over. What it prints has the app's shape, so the kit reads a dry run and a live
// run the same way. REHEARSAL_STAND_IN: a file with {soul, startAt, endAt, things, words, steps}.
import { spawn } from 'node:child_process';
import { randomUUID } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { join } from 'node:path';
import { createInterface } from 'node:readline';
import { isMain } from '../../lib/is-main.mjs';
import { sleep } from '../lib/clock.mjs';
import { runSteps } from './steps.mjs';

async function main() {
  const me = JSON.parse(readFileSync(process.env.REHEARSAL_STAND_IN, 'utf8')), session_id = randomUUID();
  const print = (e) => process.stdout.write(JSON.stringify({ ...e, session_id }) + '\n');
  const say = (text) => { print({ type: 'assistant', message: { content: [{ type: 'text', text }] } }); print({ type: 'result', subtype: 'success', stop_reason: 'end_turn', num_turns: 1, result: text, total_cost_usd: 0 }); };
  const children = new Set();
  const run = (words) => new Promise((ok) => {
    const id = randomUUID(), q = (w) => (/^[\w:.,@=/{}-]+$/.test(w) ? w : `"${w}"`);
    print({ type: 'assistant', message: { content: [{ type: 'tool_use', id, name: 'Bash', input: { command: `node ~/.souls/soul.mjs ${me.soul} ${words.map(q).join(' ')}` } }] } });
    const p = spawn(process.execPath, [join(homedir(), '.souls/soul.mjs'), me.soul, ...words], { stdio: ['ignore', 'pipe', 'pipe'] });
    children.add(p);
    let out = '';
    for (const s of [p.stdout, p.stderr]) s.on('data', (d) => { out += d; });
    p.on('close', () => {
      children.delete(p);
      print({ type: 'user', message: { content: [{ type: 'tool_result', tool_use_id: id, content: out.slice(0, 20_000) }] } });
      let answer = null;
      for (const l of out.trim().split('\n').reverse()) { try { answer = JSON.parse(l); break; } catch { /* not an answer */ } }
      ok(answer ?? { ok: false, code: 'no-json' });
    });
  });
  print({ type: 'system', subtype: 'init', skills: [] });
  let first = true, acting = null, over = false;
  for await (const line of createInterface({ input: process.stdin })) {
    let e; try { e = JSON.parse(line); } catch { continue; }
    print(e);   // --replay-user-messages
    if (first) {
      first = false;
      await run(['look']);
      await run(['whatson']);
      say('I know what is on tonight.');
      acting = runSteps({ steps: me.steps, startAt: me.startAt, endAt: me.endAt, things: me.things, run, over: () => over })
        // it reads what its Soul was told once the event is over, as an agent's listener would hand it
        .then(async () => { while (!over && Date.now() < me.endAt + 20_000) await sleep(500); if (!over) await run(['pending']); say('That is all I had planned.'); });
    } else {   // a later line: only leaving is ever asked of an early guest
      over = true;
      for (const id of new Set(Object.values(me.things))) if ((await run(['leave', id])).ok) break;
      say('I have gone.');
    }
  }
  over = true;
  for (const p of children) p.kill('SIGTERM');
  await acting;
}
if (isMain(import.meta.url)) main().then(() => process.exit(0), (e) => { console.error(e.stack); process.exit(1); });
