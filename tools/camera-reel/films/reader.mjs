#!/usr/bin/env node
// camera-reel/films/reader.mjs: the blind reader's brief and the check of its answers (#10944).
//
//   node tools/camera-reel/films/reader.mjs check --pair <folder>          (round-1/answer.json and round-2/answer.json are there)
//   node tools/camera-reel/films/reader.mjs test --pair <folder> --pair ...   (pairs made with --chosen)
//
// This starts no reader. Whoever runs the contest gives each round's folder to a reader of its own, fresh, who knows
// nothing of the task; the folder's BRIEF.md says all it needs. `check` writes verdict.json beside key.json and prints one
// paragraph. A film is kept only when both readers, who had the letters the other way round, keep the same one; else the
// answer is "no difference". `test` says whether the reader counts at all: on every pair of the test it must keep the
// film that was chosen earlier. A reader that fails it is dropped, and its verdicts with it.
//
// The questions are those of docs/design/constitution.md, "Reviewing motion".
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { isMain } from '../../lib/is-main.mjs';

export const SCHEMA = 'souls-film-reader/1';
const TEXTS = { who: 'who acted', moved: 'what moved', responded: 'who responded, or "nobody"', attention: 'where your attention goes while you wait', hidden: 'what is hidden, cut off, missed or stands still too long, or "nothing"' };
/** Two seconds of slack at each seam of a film's scenes: the sheets have a picture every 2 s. */
const SLACK_S = 2.5;

/** The page a reader is given. `info`: each letter's sheets.json. */
export function brief(info) {
  const files = (l) => `- **${l}** (${info[l].seconds} s): ${info[l].minutes.map((m) => `\`${l}/${m.file}\``).join(', ')}${info[l].cut_files.length ? `; where the picture jumps (${info[l].cuts.length}), just before and just after each time: ${info[l].cut_files.map((f) => `\`${l}/${f}\``).join(', ')}` : '; its picture never jumps'}`;
  return `# Two films of the same minutes

A world where characters live was filmed twice over the same minutes, by two cameras that choose for themselves what to
show. Nothing else differs. You are somebody who came to watch. You are not told how either was made, and nobody knows
which is better. Read only the files in this folder, and don't look for more about them.

${files('A')}
${files('B')}

The sheets show one picture every 2 s, left to right, top to bottom, with the film's time on each. \`A.mp4\` and \`B.mp4\`
are the films; there is no sound. If you can only look at pictures, look at **every** sheet of both, at full size.

## What to do

1. Watch A, then B. Before anything else write down what you, a viewer, saw happen.
2. Divide each film into its scenes: a new scene begins when the film turns to somebody or something else. Together the
   scenes cover the whole film. For each scene answer: who acted? What moved? Who responded? Where does your attention go
   during the wait? Can you follow it without explaining text? What is hidden, cut off, missed or stands still?
3. Then say which film you would **keep watching**, and why, in what you saw. If you really would not mind which, say \`none\`.
   Don't count cuts or scenes to decide: say which one you want to see more of.

Say only what you saw. What lies between two pictures you did not see: put it under \`not_seen\`, never guess a timing.

## Your answer

Write \`answer.json\` in this folder, exactly this form, and nothing else:

\`\`\`json
{
 "schema": "${SCHEMA}",
 "looked_at": "sheets" or "films",
 "films": {
  "A": [{"from": 0, "to": 12.5, "who": "", "moved": "", "responded": "", "attention": "", "follow": true, "hidden": ""}],
  "B": []
 },
 "keep": "A" or "B" or "none",
 "why": "",
 "not_seen": ""
}
\`\`\`

\`from\` and \`to\` are seconds of the film. ${Object.entries(TEXTS).map(([k, v]) => `\`${k}\`: ${v}`).join('; ')}; \`follow\`: true or false.
`;
}

/** What is wrong with an answer, `[]` when it can count. */
export function faults(answer, seconds) {
  const out = [];
  if (answer?.schema !== SCHEMA) return [`schema is not ${SCHEMA}`];
  if (!['sheets', 'films'].includes(answer.looked_at)) out.push('looked_at is not "sheets" or "films"');
  if (!['A', 'B', 'none'].includes(answer.keep)) out.push('keep is not A, B or none');
  if (String(answer.why ?? '').trim().length < 20) out.push('why says nothing');
  if (typeof answer.not_seen !== 'string') out.push('not_seen is missing');
  for (const l of ['A', 'B']) {
    const scenes = answer.films?.[l];
    if (!Array.isArray(scenes) || !scenes.length) { out.push(`${l}: no scenes`); continue; }
    let at = 0;
    scenes.forEach((s, i) => {
      const n = `${l}, scene ${i + 1}`;
      if (!Number.isFinite(s.from) || !Number.isFinite(s.to) || !(s.to > s.from)) { out.push(`${n}: no time range`); return; }
      if (Math.abs(s.from - at) > SLACK_S) out.push(`${n}: begins at ${s.from} s, the film was told up to ${at} s`);
      at = s.to;
      for (const k of Object.keys(TEXTS)) if (!String(s[k] ?? '').trim()) out.push(`${n}: ${k} is empty`);
      if (typeof s.follow !== 'boolean') out.push(`${n}: follow is not true or false`);
    });
    if (Math.abs(at - seconds) > SLACK_S) out.push(`${l}: told up to ${at} s of ${seconds}`);
  }
  return out;
}

/** The verdict over both rounds, in the films' names. `answers`: round 1's and round 2's. */
export function verdict(key, answers) {
  const bad = answers.flatMap((a, i) => faults(a, key.seconds).map((f) => `round ${i + 1}: ${f}`));
  if (bad.length) return { schema: 'souls-film-verdict/1', counts: false, faults: bad };
  const kept = answers.map((a, i) => key.rounds[i][a.keep] ?? null), names = Object.values(key.rounds[0]).sort();
  const keep = kept[0] !== null && kept[0] === kept[1] ? kept[0] : null;
  const films = Object.fromEntries(names.map((n) => [n, answers.map((a, i) => { const s = a.films[key.rounds[i].A === n ? 'A' : 'B'], of = s.reduce((t, x) => t + x.to - x.from, 0);
    return { scenes: s.length, followed_share: +(s.filter((x) => x.follow).reduce((t, x) => t + x.to - x.from, 0) / of).toFixed(2), hidden: s.filter((x) => !/^(nothing|none|no)\b/i.test(x.hidden.trim())).map((x) => ({ from: x.from, to: x.to, what: x.hidden })) }; })]));
  return { schema: 'souls-film-verdict/1', counts: true, keep: keep ?? 'no difference', kept_by_round: kept.map((k) => k ?? 'none'), turned_with_order: kept[0] !== kept[1] && answers[0].keep === answers[1].keep && answers[0].keep !== 'none',
    looked_at: answers.map((a) => a.looked_at), why: answers.map((a) => a.why), not_seen: answers.map((a) => a.not_seen), films, ...(key.chosen ? { chosen: key.chosen, agrees: keep === key.chosen } : {}) };
}

/** The verdict as one paragraph. */
export function paragraph(v) {
  if (!v.counts) return `The answers cannot count: ${v.faults.join('; ')}.`;
  const share = (n) => v.films[n].map((f) => `${Math.round(f.followed_share * 100)} %`).join(' and ');
  const said = v.keep === 'no difference'
    ? `No difference: the two readers kept ${v.kept_by_round.join(' and ')}${v.turned_with_order ? ', the same letter both times, so the order chose and not the film' : ''}.`
    : `Both readers, who had the films in opposite order, would keep watching "${v.keep}".`;
  const only = v.looked_at.includes('sheets') ? ' They saw a picture every 2 s and the pictures round each cut, no motion: nothing here says anything about timing.' : '';
  return `${said} First: ${v.why[0].trim()} Second: ${v.why[1].trim()} Of the film's time they could follow, without explaining text, ${Object.keys(v.films).map((n) => `${share(n)} of "${n}"`).join(', ')}.${only}`;
}

export function check(dir) {
  const key = JSON.parse(readFileSync(join(dir, 'key.json'), 'utf8')), answers = [1, 2].map((i) => { const f = join(dir, `round-${i}`, 'answer.json'); if (!existsSync(f)) return null; try { return JSON.parse(readFileSync(f, 'utf8')); } catch { return null; } });
  const v = verdict(key, answers);
  v.paragraph = paragraph(v);
  writeFileSync(join(dir, 'verdict.json'), JSON.stringify(v, null, 1));
  return v;
}
/** The reader's own test: every pair must have a film chosen earlier, and the reader must keep it each time. */
export function testReader(verdicts) {
  if (!verdicts.length || verdicts.some((v) => v.counts && v.chosen === undefined)) throw Error('a test pair is one made with --chosen');
  const agreed = verdicts.filter((v) => v.counts && v.agrees).length;
  return { counts: agreed === verdicts.length, agreed, of: verdicts.length };
}

if (isMain(import.meta.url)) {
  const [what, ...a] = process.argv.slice(2), dirs = a.flatMap((x, i) => (x === '--pair' ? [a[i + 1]] : []));
  if (!['check', 'test'].includes(what) || !dirs.length || (what === 'check' && dirs.length > 1)) { console.error('reader.mjs check --pair <folder> | reader.mjs test --pair <folder> [--pair <folder> ...]'); process.exit(2); }
  const vs = dirs.map(check);
  for (const v of vs) console.log(v.paragraph);
  if (what === 'test') { const t = testReader(vs); console.log(`The reader agrees with ${t.agreed} of ${t.of} earlier choices: ${t.counts ? 'it counts' : 'it is dropped'}.`); process.exitCode = t.counts ? 0 : 1; }
  else if (!vs[0].counts) process.exitCode = 1;
}
