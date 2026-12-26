// #6366: a step that pipes into `tee` takes `tee`'s status unless bash runs it with `pipefail`, so a failed command
// passes. Every `run:` under .github/workflows holding `| tee` must run with pipefail: from the step's `shell:`, its
// job's or the workflow's `defaults.run.shell`, or the script's own `set -o pipefail` / `set -euo pipefail` /
// `PIPESTATUS`. The repo job runs this file without installing anything, so it reads the small part of YAML that
// workflows use itself.
// And #10896: as the workflows stand here, what somebody from outside starts (a change from a fork, an issue, a comment)
// runs on hosted machines, whatever the repository's variables say.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const WORKFLOWS = fileURLToPath(new URL('../workflows/', import.meta.url));
const LINE = Symbol('line');
const KEY = /^((?:"[^"]*"|'[^']*'|[^\s:#'"][^:#]*?)):(?:\s+(.*))?$/;

/** A YAML subset reader: block mappings and sequences, block scalars, plain or flow scalars kept as raw text. Each
 *  mapping keeps the 1-based line of each key under LINE; a block scalar is { text, line } (line of its first row). */
export function readYaml(text) {
  const rows = text.split('\n').map((raw, i) => ({ raw, i, indent: raw.length - raw.trimStart().length }));
  let at = 0;
  const significant = () => {
    while (at < rows.length && (rows[at].raw.trim() === '' || rows[at].raw.trim().startsWith('#'))) at++;
    return rows[at];
  };
  const block = min => {
    const row = significant();
    if (!row || row.indent < min) return null;
    return row.raw.trimStart().startsWith('- ') || row.raw.trim() === '-' ? sequence(row.indent) : mapping(row.indent);
  };
  const sequence = indent => {
    const out = [];
    for (let row = significant(); row && row.indent === indent && /^-(\s|$)/.test(row.raw.trimStart()); row = significant()) {
      // The item's content starts after the dash: read it as a block at that column.
      const rest = row.raw.trimStart().slice(1);
      const pad = rest.length - rest.trimStart().length;
      if (rest.trim() === '') { at++; out.push(block(indent + 1)); continue; }
      row.raw = ' '.repeat(indent + 1 + pad) + rest.trimStart();
      row.indent = indent + 1 + pad;
      out.push(KEY.test(rest.trim()) ? mapping(row.indent) : scalar(row, rest.trim(), indent));
    }
    return out;
  };
  const scalar = (row, value, indent) => {
    at = row.i + 1;
    if (/^[|>][-+0-9]*\s*(#.*)?$/.test(value)) {
      const body = [];
      while (at < rows.length && (rows[at].raw.trim() === '' || rows[at].indent > indent)) body.push(rows[at++].raw);
      while (body.length && body.at(-1).trim() === '') body.pop();
      const cut = Math.min(...body.filter(l => l.trim()).map(l => l.length - l.trimStart().length));
      return { text: body.map(l => l.slice(cut)).join('\n'), line: row.i + 2 };
    }
    // A plain or flow scalar may continue on more-indented rows.
    const parts = [value];
    while (at < rows.length && rows[at].raw.trim() !== '' && rows[at].indent > indent && !rows[at].raw.trim().startsWith('#')) parts.push(rows[at++].raw.trim());
    return parts.join(' ');
  };
  const mapping = indent => {
    const out = { [LINE]: {} };
    for (let row = significant(); row && row.indent === indent && !/^-(\s|$)/.test(row.raw.trimStart()); row = significant()) {
      const m = KEY.exec(row.raw.trim());
      if (!m) throw new Error(`line ${row.i + 1}: not a key: ${row.raw.trim()}`);
      const key = m[1].replace(/^["']|["']$/g, '');
      out[LINE][key] = row.i + 1;
      const value = (m[2] ?? '').replace(/^#.*/, '').trim();
      if (value === '') {
        at = row.i + 1;
        const next = significant();   // a key as far left as an empty one is its neighbour; only a list may stand there
        out[key] = next?.indent === indent && !/^-(\s|$)/.test(next.raw.trimStart()) ? '' : block(indent) ?? '';
      }
      else out[key] = scalar(row, value, indent);
    }
    return out;
  };
  return block(0) ?? {};
}

/** The shell a `defaults:` (block or flow) names, or undefined. */
const defaultShell = defaults => typeof defaults === 'string'
  ? /shell:\s*(?:'([^']*)'|"([^"]*)"|([^,}]+))/.exec(defaults)?.slice(1).find(s => s !== undefined).trim()
  : defaults?.run?.shell;
/** GitHub runs a bare `shell: bash` as `bash --noprofile --norc -eo pipefail {0}`; an unset shell is `bash -e {0}`. */
const pipefails = shell => shell !== undefined && (/\bpipefail\b/.test(shell) || shell.replace(/^['"]|['"]$/g, '').trim() === 'bash');
const TEE = /(^|[^|])\|\s*tee\b/;
const OWN = /\bset\s+-[a-z]*o\s+pipefail\b|\bPIPESTATUS\b/;

/** Every `| tee` row of a workflow whose step runs without pipefail: [{ line, step, text }]. */
export function unguardedTees(text) {
  const wf = readYaml(text);
  const out = [];
  for (const [jobName, job] of Object.entries(wf.jobs ?? {})) {
    for (const step of Array.isArray(job?.steps) ? job.steps : []) {
      if (!step || step.run === undefined) continue;
      const shell = step.shell ?? defaultShell(job.defaults) ?? defaultShell(wf.defaults);
      const script = typeof step.run === 'string' ? { text: step.run, line: step[LINE].run } : step.run;
      if (pipefails(shell) || OWN.test(script.text)) continue;
      script.text.split('\n').forEach((row, k) => {
        if (TEE.test(row)) out.push({ line: script.line + k, step: `${jobName}: ${step.name ?? step.id ?? '(unnamed)'}`, text: row.trim() });
      });
    }
  }
  return out;
}

const FAILING = `on: push
jobs:
  ship:
    runs-on: ubuntu-latest
    steps:
      - name: Bundle
        run: |
          echo start
          ./bundle.sh | tee -a "$GITHUB_STEP_SUMMARY"
      - name: Guarded by its own set
        run: |
          set -o pipefail
          ./bundle.sh | tee out.txt
      - name: Or
        run: ./a.sh || ./b.sh
`;

test('a step that pipes into tee without pipefail is named at the tee row', () => {
  assert.deepEqual(unguardedTees(FAILING), [{ line: 9, step: 'ship: Bundle', text: './bundle.sh | tee -a "$GITHUB_STEP_SUMMARY"' }]);
});

test('a pipefail default, an explicit bash shell, set -euo pipefail or PIPESTATUS passes the step', () => {
  const steps = `    steps:
      - name: Bundle
        run: ./bundle.sh | tee out.txt
`;
  assert.deepEqual(unguardedTees(`defaults:\n  run:\n    shell: bash -eo pipefail {0}\njobs:\n  ship:\n${steps}`), []);
  assert.deepEqual(unguardedTees(`jobs:\n  ship:\n    defaults:\n      run:\n        shell: bash -eo pipefail {0}\n${steps}`), []);
  assert.deepEqual(unguardedTees(`jobs:\n  ship:\n    defaults: { run: { shell: 'bash -eo pipefail {0}' } }\n${steps}`), []);
  assert.deepEqual(unguardedTees(`jobs:\n  ship:\n${steps}        shell: bash\n`), []);
  assert.deepEqual(unguardedTees(`jobs:\n  ship:\n${steps}        shell: "bash"\n`), []);
  assert.deepEqual(unguardedTees(`jobs:\n  ship:\n${steps}        shell: sh -e {0}\n`).map(t => t.line), [5]);
  assert.deepEqual(unguardedTees(`jobs:\n  ship:\n    steps:\n      - run: |\n          set -euo pipefail\n          a | tee b\n`), []);
  assert.deepEqual(unguardedTees(`jobs:\n  ship:\n    steps:\n      - run: >-\n          a | tee b;\n          exit "\${PIPESTATUS[0]}"\n`), []);
  assert.deepEqual(unguardedTees(`jobs:\n  ship:\n${steps}`).map(t => t.line), [5]);
});

test('every workflow that pipes into tee runs that step with pipefail', () => {
  const found = readdirSync(WORKFLOWS).filter(f => /\.ya?ml$/.test(f)).sort()
    .flatMap(f => unguardedTees(readFileSync(WORKFLOWS + f, 'utf8')).map(t => `.github/workflows/${f}:${t.line} (${t.step}) ${t.text}`));
  assert.equal(found.join("\n"), "", "steps that pipe into tee without pipefail");
});

const HOSTED = /^(ubuntu|macos|windows)-(latest|\d+(\.\d+)?)(-arm|-intel)?$/;
const OURS = '["self-hosted","ours"]';
const FROM_OUTSIDE = /^(pull_request\w*|workflow_run|issues|issue_comment)$/;
const FROM_FORK = { 'github.repository': 'souls/world', 'github.event.pull_request': true, 'github.event.pull_request.head.repo.full_name': 'stranger/world', 'github.event.pull_request.head.repo.fork': true };
const NO_CHANGE = { 'github.repository': 'souls/world', 'github.event.pull_request': '', 'github.event.pull_request.head.repo.full_name': '' };
const FUNCTIONS = {
  startsWith: (text, start) => String(text).startsWith(start), endsWith: (text, end) => String(text).endsWith(end),
  contains: (all, one) => (Array.isArray(all) ? all : String(all)).includes(one), fromJSON: text => JSON.parse(text), always: () => true,
};

/** Every value a workflow's expression can have. What `known` does not tell is tried as nothing, as true and as each
 *  text the expression holds; a variable of the repository also as a runner of our own. In small letters: GitHub
 *  compares without regard to capitals. */
export function outcomes(expression, known) {
  const parts = expression.split(/('(?:[^']|'')*')/), texts = parts.filter((_, i) => i % 2).map(t => t.slice(1, -1).replaceAll("''", "'").toLowerCase());
  const open = new Map();
  const code = parts.map((part, i) => {
    if (i % 2) return JSON.stringify(texts[(i - 1) / 2]);
    if (!/^[\w\s.()!=&|,-]*$/.test(part)) throw new Error(`cannot read "${part.trim()}"`);
    return part.replace(/[A-Za-z_][\w-]*(?:\.[\w-]+)*(\s*\((?:\s*\))?)?/g, (word, call) => {
      if (/^(true|false|null)$/.test(word)) return word;
      const status = /^(success|failure|cancelled)\s*\(\s*\)$/.test(word);
      if (call && !status) {
        if (!Object.hasOwn(FUNCTIONS, word.slice(0, -call.length))) throw new Error(`cannot read "${word}"`);
        return `f.${word}`;
      }
      if (word in known) return JSON.stringify(known[word]);
      if (word.startsWith('inputs.')) return '""';   // a pull request has none
      open.set(word, status ? [true, false] : [...(word.startsWith('vars.') ? [OURS] : []), '', true, ...texts]);
      return `v[${JSON.stringify(word)}]`;
    });
  }).join('');
  const value = new Function('f', 'v', `return (${code});`), found = [];
  const each = (names, v) => {
    if (names.length) { for (const one of open.get(names[0])) each(names.slice(1), { ...v, [names[0]]: one }); return; }
    try { found.push(value(FUNCTIONS, v)); } catch (e) { if (!(e instanceof SyntaxError)) throw e; }   // fromJSON of what is no JSON: GitHub starts no job
  };
  each([...open.keys()], {});
  return found;
}
const whole = text => /^\$\{\{((?:(?!\}\}).)*)\}\}$/s.exec(text.trim())?.[1];

/** The names of the events that start a workflow: `on:` is one, a list or a mapping, each on one line or on several. */
const eventsOf = on => (typeof on === 'string' ? on.match(/\w+/g) ?? [] : Array.isArray(on) ? on : Object.keys(on ?? {}))
  .map(name => String(name).replace(/['"]|\s#.*$/g, '').trim().toLowerCase());

/** The jobs that somebody from outside could start on a machine that is not GitHub's, by a pull request from a fork, an
 *  issue or a comment, or by a run that one of these had started: [{ line, job, why }]. */
export function forksElsewhere(text) {
  const wf = readYaml(text), out = [];
  for (const event of new Set(eventsOf(wf.on).filter(name => FROM_OUTSIDE.test(name)))) for (const [name, job] of Object.entries(wf.jobs ?? {})) {
    const known = { ...(event.startsWith('pull_request') ? FROM_FORK : NO_CHANGE), 'github.event_name': event };
    const runner = job['runs-on'], line = job[LINE]['runs-on'] ?? wf.jobs[LINE][name];
    const say = why => out.push({ line, job: name, why });
    try {
      const key = typeof runner === 'string' && /^\$\{\{ *matrix\.([\w-]+) *\}\}$/.exec(runner)?.[1], list = key && job.strategy?.matrix?.[key];
      const on = typeof runner !== 'string' ? [runner ?? 'a workflow it calls']
        : typeof list === 'string' && !job.strategy.matrix.include ? list.replace(/^\[|\]$/g, '').split(',').map(one => one.trim())
        : whole(runner) ? outcomes(whole(runner), known) : [runner.replace(/\s+#.*$/, '')];
      const other = on.find(one => typeof one !== 'string' || !HOSTED.test(one));
      if (other === undefined) continue;
      const when = job.if === undefined ? 'true' : typeof job.if === 'string' ? job.if : job.if.text;
      if (outcomes(whole(when) ?? when, known).some(Boolean)) say(`${JSON.stringify(other)} on ${event}`);
    } catch (e) { say(e.message); }
  }
  return out;
}

const VARIABLE = "vars.LIGHT && (startsWith(vars.LIGHT, '[') && fromJSON(vars.LIGHT) || vars.LIGHT) || 'ubuntu-latest'";
const FORK = 'github.event.pull_request && github.event.pull_request.head.repo.full_name != github.repository';
const RUNNERS = `on:
  push:
  pull_request:
    paths: [a]
jobs:
  hosted:
    runs-on: ubuntu-24.04   # with a reason
  each:
    strategy:
      matrix:
        os: [ubuntu-latest, macos-15]
    runs-on: \${{ matrix.os }}
  fork-first:
    runs-on: \${{ ${FORK} && 'ubuntu-latest' || ${VARIABLE} }}
  own-only:
    if: github.event_name == 'workflow_dispatch' || (github.event.pull_request.head.repo.full_name == github.repository && needs.a.result == 'success')
    runs-on: [self-hosted, ours]
  by-hand:
    if: >-
      github.event_name == 'workflow_dispatch'
      && inputs.pr != ''
    runs-on: [self-hosted, ours]
  variable:
    runs-on: \${{ ${VARIABLE} }}
  own:
    if: needs.a.result == 'success' && !cancelled()
    runs-on: [self-hosted, ours]
  group:
    runs-on:
      group: ours
  called:
    uses: ./.github/workflows/other.yml
  some:
    strategy:
      matrix:
        os: [ubuntu-latest, ours]
    runs-on: \${{ matrix.os }}
  wrong-way-round:
    runs-on: \${{ ${FORK} && vars.LIGHT || 'ubuntu-latest' }}
  larger:
    runs-on: macos-15-xlarge
  unread:
    runs-on: \${{ vars['LIGHT'] }}
`;

test('a job that a change from a fork could start on another machine is named (#10896)', () => {
  assert.deepEqual(forksElsewhere(RUNNERS).map(j => j.job), ['variable', 'own', 'group', 'called', 'some', 'wrong-way-round', 'larger', 'unread']);
  assert.deepEqual(forksElsewhere(RUNNERS.replace('  pull_request:\n    paths: [a]\n', '')), [], 'no pull request, no fork');
  assert.equal(forksElsewhere(RUNNERS.replace('  pull_request:\n', '  pull_request_target:\n')).length, 8);
  // However the event is written, and for the others that somebody outside can cause.
  const [, jobs] = RUNNERS.split(/(?=^jobs:)/m), named = on => forksElsewhere(on + jobs).length;
  for (const on of ['on: pull_request\n', 'on: [push, pull_request]\n', 'on: { push: { branches: [a] }, pull_request: { paths: [b] } }\n', 'on:\n  - push\n  - pull_request\n', 'on:\n- "Pull_Request"   # so\n', 'on:\n  PULL_REQUEST:\n']) assert.equal(named(on), 8, on);
  // These have no pull request to ask about, so the question whose it is keeps nobody out.
  for (const on of ['on: issues\n', 'on: [issue_comment]\n', 'on:\n  workflow_run:\n    workflows: [ci]\n']) assert.ok(named(on) >= 8, on);
  const capitals = "on: pull_request\njobs:\n  a:\n    if: github.event_name == 'Pull_Request'\n    runs-on: ours\n";
  assert.equal(forksElsewhere(capitals).length, 1, 'GitHub compares without regard to capitals');
});

test('what somebody from outside starts runs on hosted machines in every workflow, whatever the variables say (#10896)', () => {
  const found = readdirSync(WORKFLOWS).filter(f => /\.ya?ml$/.test(f)).sort()
    .flatMap(f => forksElsewhere(readFileSync(WORKFLOWS + f, 'utf8')).map(j => `.github/workflows/${f}:${j.line} (${j.job}) ${j.why}`));
  assert.equal(found.join('\n'), '', 'jobs that somebody from outside could start elsewhere');
});

test("a change of the repository's own still goes where the variables say, and with none named to a hosted machine", () => {
  const own = { ...FROM_FORK, 'github.event_name': 'pull_request', 'github.event.pull_request.head.repo.full_name': 'souls/world', 'matrix.heavy': true, 'matrix.light': false };
  const { jobs } = readYaml(readFileSync(WORKFLOWS + 'ci.yml', 'utf8'));
  for (const job of ['scope', 'repo', 'qualify', 'ci-ok']) {
    assert.deepEqual(outcomes(whole(jobs[job]['runs-on']), own).find(Array.isArray), ['self-hosted', 'ours'], job);
  }
  assert.deepEqual(outcomes(whole(jobs['group-check']['runs-on']), { 'vars.GROUP_CHECK_RUNNER': '' }), ['ubuntu-latest'], 'the merge queue, with no runner named');
});
