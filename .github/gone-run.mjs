// Trial only: a Soul in Eden eats an apple from a crate to its end, by the client, and each answer is printed whole.
import { finish, run } from '../tools/client-eval/every-act.mjs';
const scrub = (t) => JSON.stringify(t).replace(/[0-9a-f]{32}(-\d+)/g, '<w>$1');
await run({ dir: process.argv[2], seats: 1, instead: async ({ seats: [s] }) => {
  const say = async (label, ...w) => { const a = await finish(s, await s.cli(...w)); console.log('SAY', label, '|', scrub(w), '=>', scrub(a).slice(0, 2500)); return a; };
  const holding = async () => { const l = await s.cli('look'); console.log('HOLDS', scrub(l.holding)); return Array.isArray(l.holding) ? l.holding : []; };
  const act = async (label, a) => { const r = await say(label, 'act', a, '--wait'); if (Number.isInteger(r?.sequence)) await say(`${label} receipt`, 'receipt', String(r.sequence)); return r; };
  for (const [words, kind, open, take] of [['crate', 'eden:crate', 'open', 'take'], ['market stall', 'eden:market_stall', null, 'take_apple'], ['shop counter', 'eden:shop_counter', null, 'take_apple']]) {
    const f = ((await s.cli('find', ...words.split(' '), '--limit', '12')).found ?? []).filter((x) => String(x.kind).split('@')[0] === kind);
    console.log('FOUND', kind, f.length);
    for (const c of f.slice(0, 2)) {
      if (open) await act('open', `${open}:${c.id}`);
      await act('take', `${take}:${c.id}`);
      const h = (await holding()).find((x) => /apple/.test(JSON.stringify(x)));
      if (!h) continue;
      for (let i = 0; i < 4; i++) await act(`bite ${i + 1}`, `bite:${h.id}`);
      await act('FINISH', `finish:${h.id}`);
      await holding(); await say('inspect after', 'inspect', h.id); await act('FINISH again', `finish:${h.id}`);
      break;
    }
  }
  for (const [words, eat] of [['croissant', 'bite'], ['bread', 'tear_off'], ['pie', 'eat_a_slice'], ['loaf', 'bite']]) {
    const f = ((await s.cli('find', words, '--limit', '12')).found ?? []).filter((x) => /croissant|bread_loaf|pie|:loaf$/.test(String(x.kind).split('@')[0]));
    console.log('FOUND', words, scrub(f.map((x) => [x.kind, x.id])));
    const c = f[0]; if (!c) continue;
    await act(`${words} take`, `take:${c.id}`);
    for (let i = 0; i < 5; i++) { const r = await act(`${words} ${eat} ${i + 1}`, `${eat}:${c.id}`); if (r?.phase !== 'done') break; }
    await holding(); await act(`${words} FINISH`, `finish:${c.id}`); await holding(); await say(`${words} inspect after`, 'inspect', c.id); await act(`${words} FINISH again`, `finish:${c.id}`);
    for (const h of await holding()) await s.cli('set-down', h.id, 'here');
  }
  return {};
} });
