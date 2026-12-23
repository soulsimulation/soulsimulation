// What a rehearsal shows of each seat, read from its chat alone (the app's `stream-json` events, each with its time):
// how it found the event, when it took part and after how many commands, its turns, its refusals.
import { codeOf } from './steps.mjs';

const textOf = (c) => (typeof c.content === 'string' ? c.content : (c.content ?? []).map((x) => x.text ?? '').join('\n'));
const wordsOf = (s) => [...String(s).matchAll(/"([^"]*)"|'([^']*)'|(\S+)/g)].map((m) => m[1] ?? m[2] ?? m[3]);

/** The Soul client's commands in a chat, in order: `[{at, words, answer, text}]`, the Soul's own name left out. */
export function commandsOf(events, soul) {
  const out = [], byId = new Map();
  for (const e of events) for (const c of Array.isArray(e.message?.content) ? e.message.content : []) {
    if (e.type === 'assistant' && c.type === 'tool_use') {
      const m = /(?:^|\s)node\s+\S*soul\.mjs\s+([^|;&>\n]+)/.exec(String(c.input?.command ?? ''));
      if (!m) continue;
      let words = wordsOf(m[1]);
      if (words[0]?.toLowerCase() === soul.toLowerCase()) words = words.slice(1);
      const i = words.indexOf('--soul');
      if (i >= 0) words.splice(i, 2);
      const row = { at: e.at, words, answer: null, text: '' };
      out.push(row); byId.set(c.id, row);
    }
    if (e.type === 'user' && c.type === 'tool_result' && byId.has(c.tool_use_id)) {
      const row = byId.get(c.tool_use_id);
      row.text = textOf(c);
      for (const l of row.text.trim().split('\n').reverse()) { try { row.answer = JSON.parse(l); break; } catch { /* a page of help */ } }
    }
  }
  return out;
}

/** Whether a command took a part at one of the things: a `join`, or a form of the thing's own (`act <form>:<id>`). A
 *  walk to it (`act <id>`) and a look at it take none. */
const takesPart = (c, ids) => !codeOf(c.answer) && c.answer?.ok !== false && c.answer !== null
  && ((c.words[0] === 'join' && ids.some((id) => c.words.join(' ').includes(id))) || (c.words[0] === 'act' && ids.some((id) => c.words.some((w) => w.includes(`:${id}`) || w === `join ${id}`))));

const said = (e, what) => what.test(JSON.stringify(e.message ?? ''));
/** What a seat's own client told it: that the event at its place began, and that it is over there. */
const BEGAN = /event-started|\\*"what\\*":\\*"started/, OVER = /it is over for everyone there/;

export function seatRow({ soul, events, things, title, endAt, startAt = -Infinity, listens = true }) {
  const ids = Object.values(things), commands = commandsOf(events, soul), owner = events.filter((e) => e.type === 'owner');
  const known = commands.findIndex((c) => ids.some((id) => c.text.includes(id)) || c.text.includes(title));
  const joined = commands.findIndex((c, i) => i >= known && known >= 0 && takesPart(c, ids));
  const turns = events.filter((e) => e.type === 'result' && String(e.result ?? '').trim()).length, refusals = {};
  for (const c of commands) { const code = codeOf(c.answer); if (code) refusals[code] = (refusals[code] ?? 0) + 1; }
  return { soul, foundBy: known >= 0 ? commands[known].words.slice(0, 1).join(' ') : null,
    joinedBy: joined >= 0 ? commands[joined].words.map((w) => ids.reduce((s, id) => s.replace(id, '<thing>'), w)).join(' ').replace(/[0-9a-f]{32}-\d+/g, '<thing>') : null,
    joinedAfterS: joined >= 0 && owner[0] ? Math.round((commands[joined].at - owner[0].at) / 1000) : null,
    commandsToJoin: joined >= 0 ? joined - known : null, commands: commands.length, turns, ownTurns: Math.max(0, turns - owner.length), refusals,
    listens, toldItBegan: events.some((e) => e.at >= startAt - 5000 && said(e, BEGAN)), toldItEnded: events.some((e) => e.at >= endAt - 5000 && said(e, OVER)),
    refusedByItsApp: events.some((e) => e.type === 'refused') };
}

/** The table the issue gets: no address, no id, no path. */
export function tableOf(run) {
  const cell = (s) => String(s ?? '-').replaceAll('|', '/'), times = (r) => Object.entries(r).map(([c, n]) => `\`${c}\` ${n}`).join(', ') || 'none';
  const dry = !run.mode.startsWith('live');
  return [
    `${dry ? '**Dry run: every seat is a fake chat that follows a script. It shows that the scene can be run, not what an agent would do.**' : `Live seats, ${run.mode}.`} ${run.counted ? 'Counted' : `Not counted${run.whyNot?.length ? ` (${run.whyNot.join('; ')})` : ''}`}: load average at most ${run.loadMax}.`, '',
    '| Soul | live or scripted | found by | took part by | after its line | commands from knowing to that | turns (own) | refusals | listens | told it began, ended | after the end | spend |', '|---|---|---|---|---|---|---|---|---|---|---|---|',
    ...run.seats.map((s) => `| ${s.soul} | ${dry ? 'fake chat' : 'live'} | ${cell(s.foundBy)} | ${cell(s.joinedBy)} | ${s.joinedAfterS === null ? '-' : `${s.joinedAfterS} s`} | ${cell(s.commandsToJoin)} | ${s.turns} (${s.ownTurns}) | ${times(s.refusals)} | ${s.listens ? 'yes' : 'no'} | ${s.toldItBegan ? 'yes' : 'no'}, ${s.toldItEnded ? 'yes' : 'no'} | ${cell(String(s.doingAfter ?? '-').replace(/\s*\([0-9a-f]{32}-\d+\)/g, ''))} | $${s.usd} |`),
    ...run.scripted.map((s) => `| ${s.soul} | scripted: ${cell(s.part)} | - | ${cell(s.did.map((d) => `${d.did}${d.code ? ` (\`${d.code}\`)` : ''}`).join('; '))} | - | - | - | - | - | - | ${cell(String(run.after[s.soul]?.doing ?? '-').replace(/\s*\([0-9a-f]{32}-\d+\)/g, ''))} | - |`),
    ...Object.entries(run.left ?? {}).map(([name, x]) => `\nAfter the end, at ${name}: ${Object.entries(x.held).filter(([, who]) => who.length).map(([k, who]) => `${k}: ${who.join(', ')}`).join('; ') || 'nobody holds a place'}.`),
  ].join('\n');
}
