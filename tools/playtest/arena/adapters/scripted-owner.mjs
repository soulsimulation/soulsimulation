// The rules of a scripted owner's seat (#751, decision D006): what a per-seat script may say, which rule a message meets
// and how a step takes words from the one before it. No model and no provider: the seat that plays them on a world is
// arena/new-engine/director.mjs. A scenario, a cast or an errand gives a seat `"adapter": "scripted-owner", "script": {...}`.
// See tools/playtest/runs/README.md.
//
// script: { rules: [{ match, ack?, do: [[eden.mjs args…], …], close?: "done"|"open", result?, supersede? }], unmatched? }
//   match      case-insensitive regular expression tested against the owner's message text; the first rule that matches wins
//   ack        reply sent with `ack <id>` (≤140 chars); default "On it."
//   do         eden.mjs argument lists run in order; "{id}" is replaced by the message id. A step that is refused
//              or fails stops the rule, unless the step ends with an options object {"onRefused": "continue"} (default "fail"):
//              then the refusal is recorded and the next step runs (#828). A refused final step still fails the request:
//              there is no next step to recover with. "{{prev.<path>}}" in an argument is replaced from the previous
//              step's JSON output (a refusal's too), e.g. "{{prev.did_you_mean[0].id}}", reading own properties only; a
//              placeholder that does not resolve fails its step without running it, and that skipped step leaves no JSON.
//              A `resolve` step (run as the client's `find`, #1921) keeps the act its first row offers (for "walk to …", the place)
//              as "{resolved}" for the steps after it, as an agent reads an id off `find` and acts on it (#1192): `give:<soul>` and `accept:<invitation>` differ every run. One
//              that reads nothing stops the rule, unless it says onRefused "continue", as a refused act can.
//   close      "done" (default): `ack <id> … --close done|failed` from the steps' outcome. "open": leave the request open
//              (the activity continues in the world) until a later rule supersedes it or the run ends; a failed step closes it.
//   supersede  text for `ack <old> "<text>" --close failed` on every request still open when this rule fires (owner redirection)
//   unmatched  text for `ack <id> … --close failed` when no rule matches (default "no scripted response")
const CLOSES = ['done', 'open'];

/** Every problem with a script, as strings (empty when valid). Used by run validation before anything starts. */
export function validateScript(script) {
  const errs = [];
  if (!script || typeof script !== 'object' || !Array.isArray(script.rules) || !script.rules.length) return ['script.rules[] required'];
  for (const k of Object.keys(script)) if (!['rules', 'unmatched'].includes(k)) errs.push(`script.${k} is unknown`);
  script.rules.forEach((r, i) => {
    const at = `script.rules[${i}]`;
    for (const k of Object.keys(r ?? {})) if (!['match', 'ack', 'do', 'close', 'result', 'supersede'].includes(k)) errs.push(`${at}.${k} is unknown`);
    if (typeof r?.match !== 'string') errs.push(`${at}.match: a regular expression string`);
    else { try { new RegExp(r.match, 'i'); } catch (e) { errs.push(`${at}.match: ${e.message}`); } }
    if (!Array.isArray(r?.do) || !r.do.every((s) => Array.isArray(s) && stepArgs(s).length && stepArgs(s).every((a) => typeof a === 'string'))) errs.push(`${at}.do: a list of eden.mjs argument lists`);
    else {
      if (r.do.some((s) => ['register', 'create', 'pair', 'listen', 'ack', 'result', 'travel'].includes(s[0]))) errs.push(`${at}.do: setup, inbox and travel commands are the adapter's own (use ack/result/close fields)`);
      r.do.forEach((s, j) => {
        const o = stepOptions(s);
        if (o) for (const [k, v] of Object.entries(o)) if (k !== 'onRefused') errs.push(`${at}.do[${j}].${k} is unknown (step options: onRefused)`); else if (!['continue', 'fail'].includes(v)) errs.push(`${at}.do[${j}].onRefused: continue or fail`);
        for (const a of stepArgs(s)) for (const m of a.matchAll(PREV)) {
          if (j === 0) errs.push(`${at}.do[0]: ${m[0]} needs a previous step`);
          if (!PATH.test(m[1])) errs.push(`${at}.do[${j}]: ${m[0]} is not a path like prev.did_you_mean[0].id`);
        }
      });
    }
    if (r?.close != null && !CLOSES.includes(r.close)) errs.push(`${at}.close: done or open`);
    for (const k of ['ack', 'result', 'supersede']) if (r?.[k] != null && (typeof r[k] !== 'string' || !r[k].trim() || r[k].length > 140)) errs.push(`${at}.${k}: 1-140 characters`);
  });
  if (script.unmatched != null && (typeof script.unmatched !== 'string' || script.unmatched.length > 140)) errs.push('script.unmatched: up to 140 characters');
  return errs;
}

/** A step is eden.mjs arguments, optionally ending with an options object ({onRefused}). */
const PREV = /\{\{prev\.([^}]*)\}\}/g, PATH = /^[A-Za-z_$][\w$]*(?:\.[A-Za-z_$][\w$]*|\[\d+\])*$/;
export const stepOptions = (s) => (s.length && s.at(-1) && typeof s.at(-1) === 'object' && !Array.isArray(s.at(-1)) ? s.at(-1) : null);
export const stepArgs = (s) => (stepOptions(s) ? s.slice(0, -1) : s);
/** bindPrev(args, prev) → {args} with every {{prev.<path>}} replaced, or {error} naming the first that does not resolve
 *  to a string or number. Own properties only: a path never reaches the prototype chain (`prev.constructor.name`). */
export function bindPrev(args, prev) {
  let error = null;
  const out = args.map((a) => a.replace(PREV, (m, path) => {
    let v = prev;
    for (const k of path.match(/[^.[\]]+/g) ?? []) v = v !== null && typeof v === 'object' && Object.hasOwn(v, k) ? v[k] : undefined;
    if (typeof v === 'string' || (typeof v === 'number' && Number.isFinite(v))) return String(v);
    error ??= `unresolved ${m}${prev ? '' : ' (the previous step printed no JSON)'}`;
    return m;
  }));
  return error ? { error } : { args: out };
}

/** The first rule whose match fits the text, or null. */
// `match` is local spec data compiled per message; a pathological pattern only slows its own seat's turn.
export function matchRule(script, text) { return script.rules.find((r) => new RegExp(r.match, 'i').test(String(text ?? ''))) ?? null; }
