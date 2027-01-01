// The maintainer gate: the merge train holds a T3 or T4 PR, and one that touches a page only the maintainer merges, until
// the maintainer has signed off. Only the train (and the advice of acceptance.mjs) asks it: no required check does, so a
// direct `gh pr merge` is not held (docs/process/agent-workflow.md#the-merge-train).
//
// Sign-off is either
//   - the maintainer's latest decisive review (approved / changes requested / dismissed) is an approval, or
//   - the `approved:maintainer` label is on the PR and the maintainer added it (the latest `labeled` event's actor),
//     for PRs the maintainer authored, which GitHub does not let them approve.
// A review counts only at the head it was given for. The label does not know its head: GitHub's event names none.
// The gate trusts the GitHub identity: an approval or label made with the maintainer's account counts as theirs.
export const APPROVED_LABEL = 'approved:maintainer';
const TIERS = ['T0', 'T1', 'T2', 'T3', 'T4'];

/** T3 and T4 need the maintainer's sign-off; T0-T2 merge on green. */
export const needsSignOff = tier => TIERS.indexOf(tier) >= 3;

/** What only the maintainer merges, whatever its tier: the rule pages and what loads them, then this gate and the train that
 *  asks it, or one change to them would let the next go free. PROOF-POLICY.yml is T3 by its own rule. */
const MAINTAINER_PATHS = [
  /^AGENTS\.md$/, /^docs\/process\/agent-workflow\.md$/, /^\.claude\/agents(?:\/.*)?$/,
  /^(?:\.claude\/)?CLAUDE\.md$/, /^\.claude\/settings(?:\.local)?\.json$/,
  /^tools\/proof\/(?:gate|tier)\.mjs$/, /^\.github\/(?:scripts\/merge-train\.mjs|workflows\/merge-train\.yml)$/,
];
export const maintainerPaths = files => files.filter(f => MAINTAINER_PATHS.some(re => re.test(f)));

/** Who most recently added `name` to an issue or PR, from its events (null if never). */
export function labelAddedBy(events, name) {
  const hit = [...events].reverse().find(e => e?.event === 'labeled' && e.label?.name === name);
  return hit?.actor?.login ?? null;
}

/**
 * The maintainer's sign-off on a PR: { ok, via: 'review' | 'label' | null, detail, warning }.
 * `reviews` from GET pulls/{n}/reviews (oldest first), `events` from GET issues/{n}/events, `labels` the PR's label
 * names, `head` the PR's head sha: with it, an approval of another commit does not count.
 */
export function maintainerSignOff({ reviews = [], events = [], labels = [], maintainer, head = null }) {
  const decisive = reviews.filter(r => r?.user?.login === maintainer && ['APPROVED', 'CHANGES_REQUESTED', 'DISMISSED'].includes(r.state));
  const last = decisive.at(-1);
  const at = last?.commit_id ? String(last.commit_id).slice(0, 12) : null;
  const stale = last?.state === 'APPROVED' && Boolean(head) && last.commit_id !== head;
  if (last?.state === 'APPROVED' && !stale) return { ok: true, via: 'review', detail: `approved by @${maintainer}${at ? ` at ${at}` : ''}`, warning: null };
  if (labels.includes(APPROVED_LABEL)) {
    const by = labelAddedBy(events, APPROVED_LABEL);
    if (by === maintainer) return { ok: true, via: 'label', detail: `\`${APPROVED_LABEL}\` added by @${maintainer}`, warning: null };
    return { ok: false, via: null, detail: `\`${APPROVED_LABEL}\` was added by ${by ? `@${by}` : 'someone unknown'}, not @${maintainer}; it does not count`, warning: null };
  }
  const why = stale ? `@${maintainer} approved ${at ?? 'an unknown commit'}, and the head is now ${String(head).slice(0, 12)}`
    : last?.state === 'CHANGES_REQUESTED' ? `@${maintainer} requested changes` : last?.state === 'DISMISSED' ? `@${maintainer}'s approval was dismissed` : `no approval from @${maintainer} yet`;
  return { ok: false, via: null, detail: `${why}: this change needs @${maintainer}'s approving review, or the \`${APPROVED_LABEL}\` label added by them on a PR they authored`, warning: null };
}

export const maintainerApproved = args => maintainerSignOff(args).ok;
