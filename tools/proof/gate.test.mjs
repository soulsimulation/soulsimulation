import { test } from 'node:test';
import assert from 'node:assert/strict';
import { APPROVED_LABEL, labelAddedBy, maintainerPaths, maintainerSignOff, needsSignOff } from './gate.mjs';
import { loadPolicy, tierFor } from './tier.mjs';

const M = 'maint';
const review = (login, state, commit_id = 'aaa111') => ({ user: { login }, state, commit_id });
const labeled = (login, name = APPROVED_LABEL) => ({ event: 'labeled', label: { name }, actor: { login } });
const unlabeled = (login, name = APPROVED_LABEL) => ({ event: 'unlabeled', label: { name }, actor: { login } });

test('only T4 needs sign-off', () => {
  assert.deepEqual(['T0', 'T1', 'T2', 'T3', 'T4'].map(needsSignOff), [false, false, false, false, true]);
  // Tiers come from tier.mjs: a tier:T4 label puts a PR behind the gate; a T3 path or a tier:T3 label does not.
  const policy = loadPolicy();
  assert.equal(needsSignOff(tierFor(['packages/kernel/src/a.ts'], policy).tier), false);
  assert.equal(needsSignOff(tierFor(['docs/a.md'], policy, ['tier:T3']).tier), false);
  assert.equal(needsSignOff(tierFor(['docs/a.md'], policy, ['tier:T4']).tier), true);
  assert.equal(needsSignOff(tierFor(['apps/web/src/a.ts'], policy, ['tier:T0']).tier), false);
});

test('the pages only the maintainer merges are named whatever their tier, and nothing beside them', () => {
  const own = ['AGENTS.md', 'docs/process/agent-workflow.md', 'docs/process/PROOF-POLICY.yml', '.claude/settings.json', '.claude/agents/lane.md', '.claude/agents/a/b.md',
    'CLAUDE.md', '.claude/CLAUDE.md', '.claude/settings.local.json', 'tools/proof/gate.mjs', 'tools/proof/tier.mjs', '.github/scripts/merge-train.mjs', '.github/workflows/merge-train.yml'];
  assert.deepEqual(maintainerPaths([...own, 'docs/a.md']), own);
  assert.deepEqual(maintainerPaths(['apps/web/AGENTS.md', 'apps/web/CLAUDE.md', 'tools/proof/gate.test.mjs', 'docs/AGENTS.md', 'AGENTS.md.txt', 'docs/process/agent-workflow.mdx', 'docs/process/PROOF-POLICY.yml.md', '.claude/settings.json.md', '.claude/skills/proof/SKILL.md', '.claude/agents-old/x.md']), []);
});

test('the maintainer\'s latest decisive review decides', () => {
  assert.equal(maintainerSignOff({ reviews: [review(M, 'APPROVED')], maintainer: M }).ok, true);
  assert.equal(maintainerSignOff({ reviews: [review(M, 'APPROVED'), review(M, 'COMMENTED')], maintainer: M }).via, 'review');
  const changes = maintainerSignOff({ reviews: [review(M, 'APPROVED'), review(M, 'CHANGES_REQUESTED')], maintainer: M });
  assert.equal(changes.ok, false);
  assert.match(changes.detail, /requested changes/);
  assert.equal(maintainerSignOff({ reviews: [review(M, 'APPROVED'), review(M, 'DISMISSED')], maintainer: M }).ok, false);
  assert.equal(maintainerSignOff({ reviews: [review(M, 'CHANGES_REQUESTED'), review(M, 'APPROVED')], maintainer: M }).ok, true);
});

test('someone else\'s approval, or none, does not count', () => {
  const r = maintainerSignOff({ reviews: [review('agent', 'APPROVED')], maintainer: M });
  assert.equal(r.ok, false);
  assert.match(r.detail, /no approval from @maint/);
  assert.equal(maintainerSignOff({ maintainer: M }).ok, false);
});

test('a review counts only at the head it was given for; the label stands by itself', () => {
  const at = (commit, rest = {}) => maintainerSignOff({ reviews: [review(M, 'APPROVED', commit)], maintainer: M, head: 'bbb222', ...rest });
  assert.equal(at('bbb222').ok, true);
  assert.equal(at('aaa111').ok, false);
  assert.match(at('aaa111').detail, /approved aaa111, and the head is now bbb222/);
  assert.equal(at(null).ok, false, 'a review of a commit nobody can name');
  assert.equal(at('aaa111', { labels: [APPROVED_LABEL], events: [labeled(M)] }).via, 'label');
});

test('approved:maintainer counts only when the maintainer added it last', () => {
  const labels = [APPROVED_LABEL];
  assert.equal(maintainerSignOff({ labels, events: [labeled(M)], maintainer: M }).via, 'label');
  const other = maintainerSignOff({ labels, events: [labeled('agent')], maintainer: M });
  assert.equal(other.ok, false);
  assert.match(other.detail, /added by @agent, not @maint/);
  // Removed and re-added by someone else: the latest add is what counts.
  assert.equal(maintainerSignOff({ labels, events: [labeled(M), unlabeled('agent'), labeled('agent')], maintainer: M }).ok, false);
  // Label events without the label on the PR now: no sign-off.
  assert.equal(maintainerSignOff({ labels: [], events: [labeled(M)], maintainer: M }).ok, false);
  assert.equal(labelAddedBy([labeled('a'), labeled('b', 'other'), labeled('c')], APPROVED_LABEL), 'c');
  assert.equal(labelAddedBy([], APPROVED_LABEL), null);
});
