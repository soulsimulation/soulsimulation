// #1774: the record of a playtest run. At close it names, per seat, the Soul client's own command log, the seat's turns and
// transcript, the persona's transcript and the observer's evidence, and the world's log: record.json in the run folder.
//
// The numbers are #1752's (tools/playtest/eval/measure.mjs, report.mjs). This module only cuts the run into instruction
// windows and feeds them in. What a seat left is PRIVATE: never attach it.
import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join, relative, resolve } from 'node:path';
import { readJson, readJsonl, writeJson } from '../lib/jsonl.mjs';
import { seatStats, judge, summarize, validateBattery } from '../eval/measure.mjs';
import { renderReport } from '../eval/report.mjs';

export const RUN_RECORD_SCHEMA = 'playtest-run-record/1';

const norm = (s) => String(s ?? '').toLowerCase().replace(/[^a-z0-9 ]+/g, ' ').replace(/\s+/g, ' ').trim();
/** The battery item an owner message is (its words, ignoring case and punctuation), or null. */
export const itemFor = (battery, text) => (battery?.items ?? []).find((it) => norm(it.instruction) === norm(text)) ?? null;

/** #1752's `observe` from an observer snapshot ({place, posture, activity, receipts}). */
export const obsOf = (snap) => ({ placeIds: snap?.placeIds ?? (snap?.place ? [snap.place] : []), place: snap?.place ?? null, posture: snap?.bodyPosture ?? null, activity: snap?.activity ?? null, receipts: snap?.receipts ?? [] });

/** The instruction windows of one seat: each owner request (an evidence pack) from its sending to the next one's, or to
 *  its own cutoff for the last. */
export function windowsOf(evidence) {
  const packs = evidence.filter((e) => e?.sentAt).sort((a, b) => Date.parse(a.sentAt) - Date.parse(b.sentAt));
  return packs.map((e, i) => ({ evidence: e, since: Date.parse(e.sentAt), until: i + 1 < packs.length ? Date.parse(packs[i + 1].sentAt) : Math.max(Date.parse(e.cutoffAt ?? e.sentAt), Date.parse(e.sentAt)) + 1 }));
}

/** One instruction window measured as a #1752 episode record. */
export function measureWindow({ win, turns = [], transcript = [], battery = null }) {
  const e = win.evidence, item = itemFor(battery, e.text);
  const samples = e.samples ?? [], first = samples[0] ?? null, last = samples.at(-1) ?? null;
  const prior = new Set((first?.receipts ?? []).map((r) => `${r.id}|${r.phase}`));
  const newReceipts = (e.receipts ?? []).filter((r) => !prior.has(`${r.id}|${r.phase}`));
  const card = e.channel === 'card' ? { state: e.resultState ?? null, outcome: e.resultState ?? null, resultAt: e.resultAt ?? null } : null;
  let verdict = { ok: null, why: 'no battery item for this message' };
  if (item) verdict = last ? judge(item.check, { obs: obsOf(last), newReceipts, card, catalog: null, noCard: e.channel !== 'card' }) : { ok: false, why: 'no observer sample in the window' };
  return {
    item: item?.id ?? e.requestId, requestId: e.requestId, instruction: e.text, channel: e.channel, repeat: 1, succeeded: verdict.ok === true, judged: verdict.ok !== null && !verdict.unknown, why: verdict.why,
    endedBy: e.cutoffReason ?? null, sentAt: e.sentAt, wallMs: win.until - win.since,
    firstMotionMs: e.firstBodyChangeAt ? Date.parse(e.firstBodyChangeAt) - win.since : null, successMs: null,
    card: card ? { state: card.state, outcome: card.outcome, acked: !!e.ackAt, closed: !!e.resultAt } : null,
    seat: seatStats(turns, transcript, win.since, win.until),
    refusals: {},
  };
}

const listDir = (d) => (existsSync(d) ? readdirSync(d) : []);
/** finishRunRecord({runDir, seats, scenario, world, log}) → record.json + MEASURES.md in the run folder, and the report text.
 *  seats: [{id, dir (the seat's harness folder: turns.jsonl, transcript.jsonl), soulId, commands (its client's command log)}]. */
export async function finishRunRecord({ runDir, seats, scenario = {}, world = {}, log = () => {} }) {
  const battery = scenario.battery?.file ? readJson(resolve(scenario.battery.file)) : scenario.battery?.items ? scenario.battery : null;
  if (battery) { const errs = validateBattery(battery); if (errs.length) throw new Error(`battery: ${errs.join('; ')}`); }
  const evidenceAll = listDir(join(runDir, 'evidence')).filter((f) => f.endsWith('.json')).map((f) => readJson(join(runDir, 'evidence', f))).filter(Boolean);
  const index = { schema: RUN_RECORD_SCHEMA, private: true, privateNote: 'Each seat\'s folder holds the owner\'s chat, the agent\'s reasoning and local paths. Never attach it, or quotes from it, to an issue, a pull request or a proof.',
    world: { log: existsSync(join(runDir, 'server', 'world.log')) ? 'server/world.log' : null },
    seats: [], episodes: [] };
  const episodes = [];
  for (const s of seats) {
    const evidence = evidenceAll.filter((e) => e.seat === s.id);
    const span = evidence.map((e) => Date.parse(e.sentAt)).filter(Number.isFinite);
    const commands = s.commands && existsSync(s.commands) ? relative(runDir, s.commands) : null;
    log(`seat ${s.id}: record is the client's command log (${commands ?? 'none written'})`);
    const turns = readJsonl(join(s.dir, 'turns.jsonl')), transcript = readJsonl(join(s.dir, 'transcript.jsonl'));
    for (const win of windowsOf(evidence)) episodes.push({ seatId: s.id, ...measureWindow({ win, turns, transcript, battery }) });
    const personaDir = join(runDir, 'personas', s.id);
    index.seats.push({ id: s.id, soulId: s.soulId ?? null, bundle: commands,
      harness: { turns: relative(runDir, join(s.dir, 'turns.jsonl')), transcript: relative(runDir, join(s.dir, 'transcript.jsonl')), listen: existsSync(join(s.dir, 'listen.jsonl')) ? relative(runDir, join(s.dir, 'listen.jsonl')) : null },
      persona: existsSync(personaDir) ? { transcript: existsSync(join(personaDir, 'turns.jsonl')) ? relative(runDir, join(personaDir, 'turns.jsonl')) : null, decisions: existsSync(join(personaDir, 'decisions.jsonl')) ? relative(runDir, join(personaDir, 'decisions.jsonl')) : null, requests: existsSync(join(personaDir, 'requests.jsonl')) ? relative(runDir, join(personaDir, 'requests.jsonl')) : null } : null,
      evidence: evidence.map((e) => `evidence/${e.requestId}.json`), window: span.length ? { first: new Date(Math.min(...span)).toISOString(), last: new Date(Math.max(...span)).toISOString() } : null });
  }
  index.episodes = episodes;
  // #1752's report counts what it judged: messages that are battery items. Follow-ups and chatter stay in the run facts.
  const shown = episodes.some((e) => e.judged) ? episodes.filter((e) => e.judged) : episodes;
  const result = { battery: battery?.battery ?? scenario.name ?? 'run', world: world.remote ? 'given-url' : `local:${scenario.world?.slug ?? 'dev'}`, seat: { adapter: scenario.seats?.[0]?.adapter ?? 'claude-headless', model: scenario.seats?.[0]?.model ?? null },
    serverCommit: world.build ?? null, repeats: 1, warmSec: 0, spentUsd: episodes.reduce((s, e) => s + (e.seat.costUsd ?? 0), 0), episodes: shown, summary: summarize(shown) };
  const md = renderReport(result);
  writeJson(join(runDir, 'record.json'), index);
  writeFileSync(join(runDir, 'MEASURES.md'), md);
  return { index, result, md };
}
