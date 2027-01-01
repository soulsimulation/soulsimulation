import { test } from 'node:test';
import assert from 'node:assert/strict';
import { check, checkpoint, MAX_BYTES } from './state.mjs';
import { collectAgenda, collectPlan, formatAgenda, parseAgenda, parsePlan, taskRow } from './status.mjs';
import { publicationFindings } from '../proof/publication.mjs';

const NOW = Date.parse('2026-11-11T12:00:00Z');
const valid = (o = {}) => ({
  owner: 'Claude coordinator', paused: false,
  bindings: { runner: 'build box ssh alias', release_job: 'job-123' },
  rules: [{ rule: 'One lane, one issue.', anchor: '#1960' }, { rule: 'Ceilings are limits.', anchor: 'https://github.com/o/r/issues/1960#issuecomment-1' }],
  updated_at: '2026-11-11T10:00:00Z', ...o,
});
const text = o => JSON.stringify(valid(o));

test('check: exactly owner, paused, bindings, rules (each anchored) and updated_at', () => {
  assert.deepEqual(check(text(), { now: NOW }), []);
  const { paused, ...noPaused } = valid();
  assert.deepEqual(check(JSON.stringify(noPaused)), ['missing field "paused"']);
  assert.deepEqual(check(text({ lanes: [] })), ['unknown field "lanes"']);
  assert.deepEqual(check(text({ rules: [{ rule: 'x', anchor: '#1', note: 'y' }] })), ['rules[0]: unknown field "note"']);
  assert.deepEqual(check(text({ rules: [{ rule: 'x' }] })), ['rules[0].anchor: #N or a github.com issue, PR or comment URL']);
  assert.deepEqual(check(text({ rules: [{ rule: 'x', anchor: 'Gene said so' }] })), ['rules[0].anchor: #N or a github.com issue, PR or comment URL']);
  assert.deepEqual(check(text({ rules: Array.from({ length: 13 }, (_, i) => ({ rule: `r${i}`, anchor: `#${i + 1}` })) })), ['13 rules, more than 12']);
  assert.deepEqual(check(text({ paused: 'no', updated_at: 'yesterday' })), ['paused: true or false', 'updated_at: an ISO time']);
  assert.deepEqual(check('[]'), ['not a JSON object']);
});

test('check: more than 6,000 bytes fails; --max-age fails an older file', () => {
  const big = text({ bindings: { note: 'x'.repeat(MAX_BYTES) } });
  assert.match(check(big)[0], /bytes, more than 6000/);
  assert.deepEqual(check(text(), { maxAgeHours: 3, now: NOW }), []);
  assert.deepEqual(check(text(), { maxAgeHours: 1, now: NOW }), ['updated_at 2026-11-11T10:00:00Z is older than 1h']);
});

const AGENDA = `# Agenda
## Lanes and order

| Lane | Order |
|---|---|
| 4 · Resident | #12 (after #99), #11, #13 |
| After release 2 | #20 |

## Needs Gene

- Off-site backups (#557): a storage target.

## Lane 4 · Resident

| Task | Ceiling (h) | Tier | Depends on | Title |
|---|---|---|---|---|
| #10 | 3 | T0 | none | Done already |
| #11 | 2 | T1 | #12 | Second |
| #12 | 4 | T3 | none | First |
| #13 | 1 | T1 | PR #50 merged | Third |

## After release 2

| Task | Ceiling (h) | Tier | Depends on | Title |
|---|---|---|---|---|
| #20 (re-scopes #20) | 3 | T1 | none · after release 2 | Later |
`;

test('parseAgenda: task rows per lane heading, dispatch order from the lanes table, the Needs Gene section', () => {
  const { tasks, needsGene } = parseAgenda(AGENDA);
  assert.deepEqual(tasks.map(t => [t.number, t.lane, t.ceiling, t.tier, t.depends]), [
    [10, 'Lane 4 · Resident', 3, 'T0', 'none'], [11, 'Lane 4 · Resident', 2, 'T1', '#12'], [12, 'Lane 4 · Resident', 4, 'T3', 'none'],
    [13, 'Lane 4 · Resident', 1, 'T1', 'PR #50 merged'], [20, 'After release 2', 3, 'T1', 'none · after release 2']]);
  assert.deepEqual(tasks.filter(t => t.lane.startsWith('Lane')).sort((a, b) => a.rank - b.rank).map(t => t.number), [12, 11, 13, 10], 'parenthesised #99 ignored; unlisted last');
  assert.equal(needsGene, '- Off-site backups (#557): a storage target.');
});

const pr = (number, o = {}) => ({ number, state: 'OPEN', isDraft: false, headRefName: `agent/${number}-x`, headRefOid: 'abcdef0123456789', mergedAt: null, labels: { nodes: [] }, ...o });
const lbl = (...names) => ({ nodes: names.map(name => ({ name })) });
const claimed = at => ({ nodes: [{ createdAt: '2026-11-10T00:00:00Z', label: { name: 'agent:claimed' } }, { createdAt: at, label: { name: 'agent:claimed' } }] });

test('taskRow: state, PR and head, who it waits on, hours since the newest claim against the Ceiling line', () => {
  const t = { number: 12, lane: 'L', ceiling: 4, tier: 'T3', depends: 'none', title: 'First' };
  const issue = o => ({ number: 12, state: 'OPEN', closedAt: null, body: '**Ceiling:** 2 agent-hours', labels: lbl('agent:claimed'), timelineItems: claimed('2026-11-11T09:00:00Z'), closedByPullRequestsReferences: { nodes: [] }, ...o });
  const r = taskRow(t, issue(), [], new Map(), NOW);
  assert.deepEqual([r.state, r.waits, r.pr, r.hours, r.ceiling], ['claimed', 'lane', null, 3, 2], 'Ceiling line wins over the table');
  assert.deepEqual(taskRow(t, issue(), [pr(40, { headRefName: 'agent/12-x', isDraft: true })], new Map(), NOW).pr, { number: 40, state: 'OPEN', head: 'abcdef01', mergedAt: null }, 'found by branch');
  const linked = p => issue({ closedByPullRequestsReferences: { nodes: [p] } });
  assert.equal(taskRow(t, linked(pr(41)), [], new Map(), NOW).waits, 'coordinator (review)', 'a T3 waits for its reader, not for the maintainer');
  assert.equal(taskRow(t, linked(pr(41, { labels: lbl('tier:T4', 'merge:ready') })), [], new Map(), NOW).waits, 'maintainer (T4 sign-off)');
  assert.equal(taskRow(t, linked(pr(41, { labels: lbl('tier:T4', 'approved:maintainer', 'merge:ready') })), [], new Map(), NOW).waits, 'merge train');
  assert.equal(taskRow(t, linked(pr(41, { labels: lbl('tier:T1', 'needs:rebase') })), [], new Map(), NOW).waits, 'lane (rebase)');
  assert.equal(taskRow(t, linked(pr(41, { labels: lbl('tier:T1') })), [], new Map(), NOW).waits, 'coordinator (review)');
  const m = taskRow(t, linked(pr(41, { state: 'MERGED', mergedAt: '2026-11-11T11:00:00Z' })), [], new Map(), NOW);
  assert.deepEqual([m.state, m.waits, m.hours, m.pr.state], ['merged', null, 2, 'MERGED'], 'hours stop at the merge');
  const ready = o => taskRow({ ...t, number: 11, ...o }, { ...issue(), labels: lbl() }, [], new Map([[12, 'OPEN'], [50, 'MERGED']]), NOW);
  assert.deepEqual([ready({ depends: '#12' }).state, ready({ depends: '#12' }).waits, ready({ depends: '#12' }).hours], ['ready', 'deps #12', null], 'an old claim label event on an unclaimed task counts no hours');
  assert.equal(ready({ depends: 'PR #50 merged' }).waits, 'coordinator (dispatch)');
  assert.equal(ready({ depends: 'none · after release 2' }).waits, 'after release 2');
});

test('collectAgenda + checkpoint: one Markdown checkpoint, bindings left out, publishable', async () => {
  const issues = {
    10: { number: 10, state: 'CLOSED', closedAt: '2026-11-11T08:00:00Z', body: '', labels: lbl(), timelineItems: { nodes: [] }, closedByPullRequestsReferences: { nodes: [pr(30, { state: 'MERGED', mergedAt: '2026-11-11T08:00:00Z' })] } },
    11: { number: 11, state: 'OPEN', body: '', labels: lbl(), timelineItems: { nodes: [] }, closedByPullRequestsReferences: { nodes: [] } },
    12: { number: 12, state: 'OPEN', body: '**Ceiling:** 4 agent-hours', labels: lbl('agent:claimed'), timelineItems: claimed('2026-11-11T11:00:00Z'), closedByPullRequestsReferences: { nodes: [pr(31, { labels: lbl('tier:T4') })] } },
    13: { number: 13, state: 'OPEN', body: '', labels: lbl(), timelineItems: { nodes: [] }, closedByPullRequestsReferences: { nodes: [] } },
    20: { number: 20, state: 'OPEN', body: '', labels: lbl(), timelineItems: { nodes: [] }, closedByPullRequestsReferences: { nodes: [] } },
    50: { number: 50, state: 'MERGED' },
  };
  const queries = [];
  const api = {
    get: async path => { assert.equal(path, 'repos/o/r/issues/1960'); return [{ body: AGENDA }]; },
    graphql: async q => {
      queries.push(q);
      if (/latestRelease/.test(q)) return { repository: { latestRelease: { tagName: 'v0.124', publishedAt: '2026-11-11T07:00:00Z' }, pullRequests: { nodes: [] } } };
      if (/search\(/.test(q)) { assert.match(q, /merged:>=2026-11-11T07:00:00Z/); return { search: { issueCount: 5 } }; }
      return { repository: Object.fromEntries([...q.matchAll(/i(\d+): issueOrPullRequest/g)].map(m => [`i${m[1]}`, issues[m[1]]])) };
    },
  };
  const a = await collectAgenda({ repo: 'o/r', agenda: 1960, api, now: NOW });
  assert.ok(queries.every(q => !/mutation/.test(q)), 'read-only');
  assert.deepEqual(a.rows.map(r => [r.number, r.state, r.waits]), [[10, 'merged', null], [11, 'ready', 'deps #12'], [12, 'review', 'maintainer (T4 sign-off)'], [13, 'ready', 'coordinator (dispatch)'], [20, 'ready', 'after release 2']]);
  const md = formatAgenda(a);
  assert.match(md, /\*\*Release:\*\* last v0\.124 at 2026-11-11T07:00Z; 5 PRs merged since, 1 of them agenda tasks \(#10\)\./);
  assert.match(md, /- #12 PR #31: T4 sign-off/);
  assert.match(md, /On: #12 \(review\)\. Next: #11 \(depends on #12; open: #12\)\./);
  assert.match(md, /\| #12 \| review \| #31 @abcdef01 \| maintainer \(T4 sign-off\) \| 1\.0h \/ 4h \| First \|/);
  const out = checkpoint(valid(), a);
  assert.match(out, /## Standing rules\n\n1\. One lane, one issue\. \(#1960\)\n2\. Ceilings are limits\./);
  assert.ok(!out.includes('job-123') && !out.includes('ssh alias'), 'bindings never appear');
  assert.deepEqual(publicationFindings(out, { denylist: [] }), []);
});

// The plan's form (#6385): one page, its lists as headings, an area in bold, that area's tasks below it.
const PLAN = `One page: what we work on, in which order.

# 1. First: the essentials
A sentence about the order.

**Release, front door and checks**
- [x] #6552 The publication guard refuses the one Souls folder · 1 h
- [ ] #6088 Client K37 · Rename the client file, keeping the old address working · 0.5 h
- [ ] #6341 The live front door answers 404 for a world's safety page · 1.5 h · after #6088
- [ ] soulsimulation/soul#907 A cut-off file stops every away turn

**Intent to screen**
- [ ] #6546 The errands battery with a live model on the new engine

# 2. Then

**Release, front door and checks**
- [ ] #6554 The coordinator's status tool reads the plan · 1.5 h
- [ ] #6398 Versions: a world states the client it recommends · 3 h · after #6216, #6341
- [ ] #6341 The live front door answers 404 for a world's safety page

# 3. This week and next

**Intent to screen**
- [ ] #6547 A check that fails when an agent must read more before it can act · 1 h

# 4. Later

**Intent to screen**
- [ ] #6545 The yardstick: seconds from the owner's message to the first changed pixel

# 5. Waiting for the owner's word

**Together**
- [ ] #11646 One Soul alone can't build anything, however small

# Low lists
- #11836 Stays up
`;

test('parsePlan: lists 1 to 3 by area, each task once, ceiling, after, ticked is done; what waits for the owner', () => {
  const { tasks, needsGene, elsewhere } = parsePlan(PLAN);
  const R = 'Release, front door and checks', I = 'Intent to screen';
  assert.deepEqual(tasks.map(t => [t.number, t.lane, t.list, t.rank, t.ceiling, t.depends, t.done]), [
    [6552, R, 1, 0, 1, 'none', true], [6088, R, 1, 1, 0.5, 'none', false], [6341, R, 1, 2, 1.5, '#6088', false], [6546, I, 1, 3, null, 'none', false],
    [6554, R, 2, 4, 1.5, 'none', false], [6398, R, 2, 5, 3, '#6216, #6341', false], [6547, I, 3, 6, 1, 'none', false]]);
  assert.equal(tasks[1].title, 'Client K37 · Rename the client file, keeping the old address working');
  assert.equal(needsGene, "**Together**\n- [ ] #11646 One Soul alone can't build anything, however small");
  assert.deepEqual(elsewhere, ['soulsimulation/soul#907 A cut-off file stops every away turn']);
});

test('taskRow on a plan task: the footer ceiling wins, then the checklist, then the old Ceiling line; a tick is merged', () => {
  const { tasks } = parsePlan(PLAN);
  const t = n => tasks.find(x => x.number === n);
  const issue = (body, o = {}) => ({ number: 1, state: 'OPEN', body, labels: { nodes: [] }, timelineItems: { nodes: [] }, closedByPullRequestsReferences: { nodes: [] }, ...o });
  const at = Date.parse('2026-12-07T00:00:00Z');
  assert.equal(taskRow(t(6554), issue('It reads `**ceiling 3 agent-hours**`.\n**Ceiling:** 9\n---\n**ceiling 1.5 agent-hours** (usually about 0.75)'), [], new Map(), at).ceiling, 1.5);
  assert.equal(taskRow(t(6398), issue('**Ceiling:** 9'), [], new Map(), at).ceiling, 3, 'the checklist before the old line');
  assert.equal(taskRow({ ...t(6398), ceiling: null }, issue('**Ceiling:** 9'), [], new Map(), at).ceiling, 9);
  assert.deepEqual(['state', 'waits'].map(k => taskRow(t(6552), issue(''), [], new Map(), at)[k]), ['merged', null], 'ticked, nothing open on GitHub');
  const open = { number: 70, state: 'OPEN', isDraft: false, headRefName: 'agent/6552-x', headRefOid: 'abcdef0123', mergedAt: null, labels: { nodes: [] } };
  assert.equal(taskRow(t(6552), issue(''), [open], new Map(), at).state, 'review', 'GitHub says otherwise: an open PR wins over the tick');
  assert.equal(taskRow(t(6398), issue(''), [], new Map([[6216, 'OPEN'], [6341, 'CLOSED']]), at).waits, 'deps #6216');
});

test('collectPlan + checkpoint: the plan gives a non-empty table of open tasks for each area, publishable; a page it cannot read is an error', async () => {
  const open = n => ({ number: n, state: 'OPEN', body: '', labels: lbl(), timelineItems: { nodes: [] }, closedByPullRequestsReferences: { nodes: [] } });
  const issues = Object.fromEntries([6552, 6088, 6341, 6554, 6398, 6546, 6547, 6216].map(n => [n, open(n)]));
  issues[6088] = { ...open(6088), state: 'CLOSED', closedAt: '2026-12-07T08:00:00Z', closedByPullRequestsReferences: { nodes: [pr(6700, { state: 'MERGED', mergedAt: '2026-12-07T08:00:00Z' })] } };
  issues[6554] = { ...open(6554), body: '**ceiling 1.5 agent-hours** (usually about 0.75)', labels: lbl('agent:claimed'), timelineItems: claimed('2026-12-07T11:00:00Z') };
  const gets = [];
  const api = {
    get: async path => { gets.push(path); return [{ body: PLAN }]; },
    graphql: async q => {
      if (/latestRelease/.test(q)) return { repository: { latestRelease: { tagName: 'v0.157', publishedAt: '2026-12-06T10:30:00Z' }, pullRequests: { nodes: [] } } };
      if (/search\(/.test(q)) return { search: { issueCount: 3 } };
      return { repository: Object.fromEntries([...q.matchAll(/i(\d+): issueOrPullRequest/g)].map(m => [`i${m[1]}`, issues[m[1]]])) };
    },
  };
  const a = await collectPlan({ repo: 'o/r', plan: 6385, api, now: Date.parse('2026-12-07T12:00:00Z') });
  assert.deepEqual(gets, ['repos/o/r/issues/6385'], 'the plan alone');
  assert.deepEqual(a.rows.map(r => [r.number, r.state, r.waits]), [[6552, 'merged', null], [6088, 'merged', null], [6341, 'ready', 'coordinator (dispatch)'],
    [6546, 'ready', 'coordinator (dispatch)'], [6554, 'claimed', 'lane'], [6398, 'ready', 'deps #6216 #6341'], [6547, 'ready', 'coordinator (dispatch)']]);
  const md = formatAgenda(a);
  assert.match(md, /^Plan #6385 on o\/r/);
  assert.match(md, /1 of them plan tasks \(#6088\)/);
  assert.match(md, /## Release, front door and checks\n\nDone 2 of 5\. On: #6554 \(claimed\)\. Next: #6341 \(depends on #6088\)\./);
  assert.match(md, /\| #6554 \| claimed \| — \| lane \| 1\.0h \/ 1\.5h \|/);
  assert.ok(!/\| #6552 \||\| #6088 \|/.test(md), 'done tasks are counted, not listed');
  assert.ok(md.indexOf('## Release, front door') < md.indexOf('## Intent to screen'), 'areas in the order of the page');
  assert.match(md, /\| #6547 \| ready .*\| 3\. A check that fails/, 'its list before the title');
  assert.match(md, /not looked up here .*\n\n- soulsimulation\/soul#907 /);
  assert.match(md, /From the plan:\n\n\*\*Together\*\*/);
  const out = checkpoint(valid(), a);
  assert.ok(out.includes('| #6341 | ready |'), 'the lane table is not empty');
  assert.deepEqual(publicationFindings(out, { denylist: [] }), []);
  await assert.rejects(collectPlan({ repo: 'o/r', plan: 1, api: { ...api, get: async () => ({ body: '| Lane | Tracker |' }) } }), /no task this reads/);
});
