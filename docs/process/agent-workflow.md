# Agent workflow

How one change gets from an issue to `main`, and how several coding agents and people share the repository. Most changes
to Souls are made by coding agents, supervised by the maintainer; people follow the same path. The rules that bind every
change are in [AGENTS.md](../../AGENTS.md). Who decides what, lanes, limits and releases: the
[coordinator contract](development-coordinator.md).

```
issue → branch → change + focused tests → proof at the PR's tier → PR → CI + review → merge → release
```

## Where information belongs

The issue is the unit of responsibility; the PR is the unit of integration.

| Information | Home |
|---|---|
| Product principles and long-term possibilities | [Constitution](../design/constitution.md), [vision](../design/vision.md), design documents |
| Direction and unresolved product questions | [Roadmap](../design/roadmap.md), linking to relevant parent issues |
| A concrete investigation, decision, bug or feature | GitHub issue: outcome, acceptance, exclusions, dependencies and proof tier |
| A larger outcome | Parent issue (`type:epic`) with independently reviewable children, created as they become concrete |
| Implementation, checks and proof | PR and its linked artifacts |
| What is live | Release/tag and deployment receipt, not the issue's open/closed state |

Plans for individual tasks, briefs and status notes live in the issue and its comments, never in the tree. Do not maintain
a second task-status table in the repo. An aspiration does not need an issue for every imagined feature: promote it when
there is a useful next decision, investigation or implementation to assign. Roadmap themes are not delivery dates or
authorization. Keep speculative alternatives and non-goals in the design doc.

## The issue

Work starts from a GitHub issue: a bug, a feature or a playtest finding. Triage labels it with an area and a proof
tier, tries a reproduction on a fake-mind world, and marks it ready for an agent or for the maintainer's decision
([how to triage](triage.md)).

- **Ready.** `agent:ready` means that the outcome and acceptance are clear, the required evidence is known, dependencies
  permit work and the necessary resources and authority exist. Imported or old issues need a current-main check before
  they become ready: an old failure is a finding to verify, not proof that a rewrite is needed.
- **An issue is not a launch.** Opening an issue, marking it ready or updating
  [#6385](https://github.com/soulsimulation/soulsimulation/issues/6385) starts no workers. An issue does not grant
  implementation or release authority.
- **An issue records a claim.** Before starting, an agent assigns the issue to itself (or to the person running it) and
  adds the `agent:claimed` label. Record the active worker/session and scope in a comment. Nobody else starts on a claimed
  issue; confirm the outgoing writer has stopped before takeover. A label is not an atomic filesystem lock. Under the plan
  (#6385) a lane takes the task its coordinator gives it: one authorized, ready issue after the coordinator checks current
  evidence, dependencies and holds. Outside the plan, pick from issues labelled `agent:ready`. Unclaim (remove the label,
  unassign) when you stop without a PR.
- **Before dispatch** name the journey, binding choices, acceptance, exclusions, affected files, proof and
  [limit](development-coordinator.md#features-and-lanes) ([template](../../.github/ISSUE_TEMPLATE/task.yml)). Inspect open
  PRs and claims for shared contracts and assumptions. Sequence coupled changes or agree the interface first; a text merge
  can succeed while semantics conflict. Use separate mutable data and ports, share read-only assets, and reserve quiet
  measurement slots. Check again when a shared contract changes and at integration; do not continuously synchronize
  independent branches or repeatedly rebase just because main moved. Escalate semantic conflicts to the coordinator and the
  relevant owner.

### The plan, and the parts of the project

- **The plan.** [#6385](https://github.com/soulsimulation/soulsimulation/issues/6385) and its linked trackers
  specify outcomes, candidate order and holds. A task on a list does not launch a worker.
- **Parts:** engine, world model, Soul Actions, Soul gateway and Soul API, Soul client, creator client, public
  stream, scene renderer, camera, app shell, identity and directory, infrastructure. Every task names its part, its
  tranche and any release or live proof it needs.

### Bounded execution

A worker owns the requested outcome, not an open-ended engineering domain. Record the authorized endpoint (for example, a
reviewed PR or a released change), acceptance and exclusions before editing. A task carries a ceiling in agent-hours,
splitting work above four hours by default. Stop and report at the stated limit. It is not permission to omit evidence.
Split larger outcomes into useful, independently reviewable slices; do not silently narrow the requested result or open
every speculative child up front.

- Finish one active implementation before pulling another. Keep necessary stacks shallow and explicit; do not build on an
  unresolved product assumption.
- Review findings and routine compatibility repairs within the acceptance belong to the current task, and so does
  whatever its scene needs in its zone. Outside the zone: [how work is done](../../AGENTS.md#how-work-is-done). The
  maintainer is asked only where it changes a priority or spend.
- Continue through routine milestones, focused checks, proof and review corrections without asking whether to continue.
  Stop at the endpoint, a requested review stop, an actual blocker needing access or a decision, or the agreed budget.
  Continue independent authorized work while a decision is pending.
- Record whether a time limit means active work or elapsed time; never substitute one for the other. A goal is complete only
  when its endpoint is met, and conveys no extra merge, release, spending or approval authority. Do not claim that
  unattended continuation has been enabled when it has not.
- If no coordinator is assigned, a worker finishes its bounded assignment and records an integration handoff without
  self-appointing as release owner.

### Contributions from play

A contributor may report a problem or try an idea in an isolated copy. Use the minimum permitted evidence. Keep raw
transcripts local by default and separate permission to inspect a session from permission to share a report, spend compute
or publish through an owner's account. A report can end with a private note. Treat a suspected intent as an inference and
attach the observable steps. For shared work, find an existing issue, check current behavior and identify the adoption
decision. Keep personal preferences local and let worlds choose compatible contributions. A shared meaning needs its
consumers, compatibility and a second use checked. Follow [CONTRIBUTING.md](../../CONTRIBUTING.md) and the same review,
proof and merge rules for outside submissions. The project owner decides adoption. After release, invite a fresh attempt at
the original experience.

## Branch, change and tests

- **One branch per issue:** `agent/<issue>-<slug>`, for example `agent/412-reading-seat`, cut from the current
  `origin/main`. One worktree per branch when several agents share a machine. Never commit to `main`, never
  force-push a branch someone else is reviewing.
- **Small PRs.** A PR does one thing and can be reviewed in one sitting. A large issue is split into issues that each
  merge on their own; link them from a `type:epic` issue.
- **Feature flags for unfinished work.** Work that is not ready for visitors merges behind a flag that defaults to off,
  rather than living on a long branch. Remove the flag in a follow-up once the feature ships.
- **Write the change with its tests.** Iterate with `node --test` on the touched files and `tsc -p` of the touched packages
  ([testing](../testing.md)). Run the walk, bundle or conformance check when your change can affect it. Never run a live
  model locally; never point a test at production data. Launcher test files take free ports from
  `tools/lib/test-port.ts`, so they can run beside other jobs.
- **Keep the agent's context small:** read with search and line ranges, run focused commands, and summarise large outputs in
  a file under `.local/` instead of pasting them. Start a fresh session rather than letting one grow without bound.
- A change in behaviour updates its doc in the same PR.

Two PRs that both append to one shared file conflict every time. So nothing a PR routinely adds goes in a shared file:

| Instead of | Do |
|---|---|
| editing `CHANGELOG.md` | add one fragment, `changes/<pr-or-slug>.md` ([format](../../changes/README.md)); the `release` workflow compiles the fragments into `CHANGELOG.md` |
| editing an existing conformance record | add a new supplement for your change in `packages/conformance/conformance/` ([conformance](../../packages/conformance/conformance/README.md)); older supplements are never edited |
| committing generated output | let CI build it: the changelog and the web build are produced by workflows, not committed by PRs |
| re-pinning a baseline inside a feature commit | regenerate the walk or bundle baseline (`--write`) in its own commit, with the reason in the message, after rebasing |

## Proof

[PROOF-POLICY.yml](PROOF-POLICY.yml) maps changed paths to a tier, and `node tools/proof/tier.mjs` prints yours.

| Tier | Typical change | Proof |
|---|---|---|
| T0 | docs, tools, process, CI | lint |
| T1 | engine (`v2/`), server or package logic, nothing visible | focused tests and typecheck |
| T2 | visible UI or behaviour | T1 plus one uncut, real-speed clip of the changed journey on a fake-mind world (phone too when layout changed); the `proof` skill records it |
| T3 | Soul behaviour, navigation, the shared protocol, shared or brittle code | T2 plus a scenario playtest with two repeats per arm; scripted Souls are enough, thinking ones for what the owner names |
| T4 | the release head | a green full run of CI on `main` (or the reason in one line), live walks, cdn-walk, changelog |

**Proof levels are not equal.** A unit test proves the code does what the test says. A scripted e2e proves a script
can drive the page. Only a walk on the real URL with real input proves a person can do it. Don't call a visible change
done on the first two alone. Report what failed as plainly as what passed, and record a check you could not run as
unverified rather than passing.

## PR body

A green, reviewed PR is never blocked by its description: `proof-ok` always passes. The required minimum is:

- the issue link (`Closes #n`, a bare `#n` or the issue's URL);
- a one-line summary of the change;
- the CI run link, which the author adds.

The evidence for each acceptance criterion is asked for too ([AGENTS.md](../../AGENTS.md)). The issue's acceptance criteria
are written before any code. The [template](../../.github/pull_request_template.md) is a fuller journal entry, welcome and
advisory:

- **Problem**, linking the issue.
- **Acceptance**: every criterion from the issue, each marked met (with evidence), `unmet:` or `deferred: #n`.
- **Proof**: clips, images and a `proof.json`, uploaded with `node tools/proof/upload.mjs`. Proof never goes in the tree.
- **Self-audit**: commands run and their results, failed attempts kept, a side-effects check (for example, the
  context a Soul sees for absent, distant and nearby objects), known limits.
- **Docs touched**, and the **changelog**: a fragment in [`changes/`](../../changes/README.md) for anything users notice, or
  the `no-changelog` label.

`node tools/proof/acceptance.mjs check` gives advice on a body locally, and with `--strict` reports a full journal entry as
pass or fail. No check on GitHub reads a body for device details: run the
[publication check](publication-privacy.md) on it before you post. When an issue has no acceptance yet, or you write a full entry with
a `proof.json`: [one milestone](milestone.md). When a goal needs several PRs: [a tranche](tranche.md).

**Who did what.** Record who executed a change, who reviewed it and who authorized its release separately. A GitHub account
name, commit trailer or green check alone does not establish human review. The PR should concisely identify the agent
tool/model when known, the actual review receipt and any maintainer decision being relied on. Record uncertainty rather than
infer a model from the task's requested model. Use existing provider co-author trailers where accurate; preserve meaningful
contribution attribution in squash messages. Do not invent accounts, reviewer identities or historical attribution. Preserve
private/noreply email settings and existing human/source credits. A previous approval applies only within its stated scope.
Do not expose private session links or raw chats. An automated reviewer is identified as automated; a tool running as the
maintainer does not supply fresh approval. Existing history is not rewritten for cosmetic attribution changes.

## Review

**Every change to code gets one reader** who did not write it, agent or person, and who reads the final patch at its exact
head. Their GO is the sign-off, at every tier. Ask for one: none comes by itself. Documents and data need no reader unless
the task asks for one. But skills, process pages, release lists, the client pin (`v2/client/release.json`) and baselines do
need one, and workflows and scripts are code.

What a reviewer checks:

1. **Correctness.** Does the change do what the issue asks, and nothing it shouldn't? Read the diff against the code
   around it, not just the description.
2. **Proof matches the tier.** The PR's tier comes from [PROOF-POLICY.yml](PROOF-POLICY.yml). A T2 change without a
   clip, or a T3 change without its playtest, is not ready. Does the evidence support each acceptance claim?
3. **Invariants.** Engine determinism, no second movement path, BUILDSAFE refusal of unsafe edits, seat heights from
   geometry ([build safety and seats](../architecture/engine-contract.md#god-mode-build-safety-and-seats)), joining and leaving
   ([joined work](../architecture/group-builds.md#rules-that-bind-joined-work)), the model budget, fake minds in tests
   ([AGENTS.md](../../AGENTS.md)).
4. **Baselines and pins.** A walk or bundle baseline change, or a conformance supplement, is its own commit with a
   stated reason. Read the numbers: a worse line needs an explanation, not just a re-pin.
5. **Docs and changelog.** Changed behaviour updates its doc; a user-visible change has a fragment in `changes/`.
6. **Public safety.** No secrets, device details, personal data or spend figures in source, docs, commits, GitHub
   discussions or proof attachments. Check exact outgoing text/JSON with `tools/proof/publication.mjs`; inspect
   media separately. [Publication privacy](publication-privacy.md) also covers private repositories.

The evidence:

- **[Motion review](../design/constitution.md#reviewing-motion).** Visual evidence is an uncut clip at normal speed with a
  scrub bar, so the reviewer can see timing, hitches and what happens between frames. Contact sheets and single screenshots
  hide exactly the problems that matter.
- **Real input.** For a visible journey, the clip shows a real browser on the real page with real clicks or touches.
- **Environment noted.** A timing result says the neutral environment label, hardware class and measured load,
  without machine names, addresses or operational identifiers. A timing bar that cannot be
  measured on a busy machine is recorded as unverifiable there, not as passing or failing.
- **Links, not files.** Clips, logs and reports are linked from the PR. They are never committed.

Record the exact source SHA, reviewer/model, findings and their disposition in the PR. An independent Claude or Codex
reviewer may do it; do not require duplicate provider reviews, and preserve a failed provider run: a separate review does
not turn it into a pass. Answer each finding with a fix or a reason. Fix in a new commit (don't rewrite history under
review), reply with what changed, and re-run only the checks the fix affects. Ensure the final change is covered.

`@claude` in a PR review or review comment (the `claude` workflow; not issues or issue comments) answers a question,
iterates on review feedback or pushes a fix to the PR branch. Only the owner, members and collaborators can trigger it.

## The merge train

After required review, authority and checks, label the PR `merge:ready`, or, only where the train would not hold it, enqueue
it directly with `gh pr merge <n> --squash`. The `main` ruleset requires `ci-ok`, `gitleaks`, `path-guard`, `scrub-guard`, `proof-ok` and
`fragment`, and every review thread resolved. Every push to a ready PR runs its CI with no label, and the merge queue does not
run its tests again: it only checks that the combined code compiles ([CI window](../testing/ci.md#ci-window)).

GitHub's merge queue is on. Each run of the train (`.github/workflows/merge-train.yml`; the full flow is in its header) puts
every ready PR into the queue at its head, with no rebase and no re-test, behind `main` or not.

- `needs:rebase` means a real conflict with `main` and nothing else. The train names the conflicted files and comments once;
  the author rebases. Once GitHub reports the PR free of conflict, the train takes the label off and enqueues it.
- `queue:dropped`: the queue dropped the PR. It loses `merge:ready` and gets one comment with the reason; fix it and relabel.
- Removing `merge:ready` takes a PR out. A PR with a conflict starts no train run by its label;
  `gh workflow run merge-train.yml --ref main` starts one.
- A PR with any file outside the low-risk paths (`LOW_RISK` in `.github/scripts/ci-scope.mjs`) waits, keeping its label,
  while eight such PRs are queued or set to auto-merge.
- It takes only this repository's own branches; a maintainer merges a fork's PR, naming the commit they read.

**Who signs.** The [reader's GO](#review) is the sign-off for code at every tier, and with green required checks the change
lands. The coordinator may hold one by name, with the reason. The author never signs.

**What the train asks beyond that.** It holds T4 and every PR that touches a file under 3 below (one already queued is
taken out), until the maintainer has approved: their approving review, or on a PR they authored the label
`approved:maintainer` added by them (`tools/proof/gate.mjs`). The review counts only at the head it was given for; the
label does not know its head, so before you push to the PR, take it off. A review or label from any other identity does
not count; approving reviews and `proof:waived` are not delegated. Every other PR, T3 included, lands without the maintainer.
The train can't see a reader's GO, so where [one is due](#review) add `merge:ready` only once you have it. Only the train
holds: a direct `gh pr merge` is not stopped, so never use one to get past it.

**Only the maintainer decides** (T4, the release head, is theirs too: [release owner](../release.md#release-owner)):
1. Production data deletes or restores.
2. Money: raising model budgets, Modal caps or paid plans, or adding a paid service.
3. Policy: `AGENTS.md`, `docs/process/PROOF-POLICY.yml`, `docs/process/agent-workflow.md`,
   `.claude/settings.json` and `.claude/agents/*`; what loads them or adds to them (`CLAUDE.md` in the
   root and in `.claude/`, `settings.local.json` there); and the gate itself (`tools/proof/gate.mjs`, `tools/proof/tier.mjs`,
   `.github/scripts/merge-train.mjs`, `.github/workflows/merge-train.yml`). Agents may draft these PRs; the maintainer
   merges them.
4. Hosts and accounts: DNS, services that are not Soul's, SSH keys, GitHub organization/plan/settings and bot identities.
5. Irreversible third-party publishing, such as registry submissions, outreach or posts.
6. Product decisions they have not already made: high-level priorities and wishes, and hardware purchases.
   Engineering choices, design notes and the order of work inside the plan included, are the coordinator's
   (6 December 2026); it says what it decided in the daily update.

The coordinator owns routine gates, approved releases, tags, release notes, runner variables, worktree pruning,
label hygiene, stale issue/PR closure and CI triage within the authorized agenda and existing budgets. Adopting outside
work stays with the maintainer. Do not bypass a failing required check.

**Stacked PRs.** Keep stacks short-lived: a stacked branch lands within about 4 hours or merges into `main` early, and
the integrator lands the base first, so fixes never sit off `main` while later work builds on them. When a PR
squash-merges, the `restack` workflow retargets the PRs stacked on it to its base and merges that base forward, against the
child's own fork point, as an ordinary merge commit that is never forced. A real conflict pushes nothing; the child gets
`needs:rebase` and a comment naming the files. A PR with no commits of its own is left untouched. To redo one by hand, run
`gh workflow run restack.yml -f pr=<merged PR>`.

## After the merge

`main` is always releasable. A qualified implementation lands at merge; a release is a separate step with its own
approval ([release](../release.md)). Report merged and released separately. Close an issue only when its acceptance is
evidenced, or explicitly record why it is superseded/not planned. Split partial outcomes or link remaining criteria
instead of marking them done. Keep historical findings intact with a prominent superseding note where necessary. A
failed or missing proof remains failed or unverified after the paperwork changes. With each release the coordinator
posts a table of the tasks merged since the last one: ceiling, hours taken, and how each ended (done, stopped at the
ceiling, stopped on scope).

## Handoff

Provider memory and local chat history must not be the only record of a decision or unfinished work. Claude Code and Codex
follow the same AGENTS.md, workflow and Markdown skills. Before stopping or switching owners, leave a short issue/PR
checkpoint with:

- Branch and base/current SHA; durable WIP ref or recoverable patch.
- Acceptance already met, unresolved assumptions, failed/unverified checks and evidence links with environment identity.
- Active jobs, output locations and resources in use; put private operational details in approved private records.
- Next action, blockers, approvals and stop conditions.

Public handoffs use relative paths and neutral resource labels; run the [publication check](publication-privacy.md) on them.
For long work, include an ETA range with its scope, confidence and observation time, or state what prevents an estimate:
unknown is better than an invented date. Update it when new evidence changes the result, blocker or estimate; do not spend
model turns refreshing unchanged status.

Confirm the outgoing writer has stopped before reusing its workspace. Resume existing jobs and valid evidence;
switching provider is not a reason to repeat a gate, rebuild unchanged artifacts or discard work. Clean up a workspace only
after its source and evidence are durable and its owner has finished. On a remote checkout use one writer per checkout and
isolated test data; never copy credentials or bypass hooks.

Use cloud execution for ordinary implementation/tests when its actual setup and access have been demonstrated. Use laptops
for required native/browser/audio proof and quiet measurements. Use approved models within the maintainer's
limits, and verify that they are actually available. Report each provider's usage with its source, observation time, quota or
reset if available, and unknown fields: unknown usage is not zero, and one provider's meter cannot measure another.
Cross-provider delegation is optional, bounded and recorded. Never silently fall back to separately billed API access or start
recursive worker pools.

## Who starts agents

There are no scheduled agents. Nothing wakes up on a timer to pick issues, open PRs or ship releases. A coordinator's
bounded, expiring in-session watch is a wait, not a scheduled agent. The maintainer sets priorities and may authorize a
development owner to select and start bounded workers within that agenda. A launch records scope, worker ceiling,
budget/resource policy, stopping point, and merge/release authority. Delegation does not waive proof, budget or production
safeguards. The only automation that runs on its own is CI, scheduled checks, label sync, the merge train and restack, which
check and land work and never start it. Do not silently interrupt another owner to free capacity.

**What the maintainer can say to a running coordinator:** "Reduce to two" stops new dispatch and checkpoints/drains excess
workers at safe boundaries. "Pause new work" lets existing work reach a recoverable checkpoint. "Stop now" interrupts
execution, then checks active processes and leaves exact resume instructions; a production activation still needs a safe
recovery decision. None of these instructions authorizes deleting unfinished work, skipping checks or abandoning an active
deployment unsafely.

**What the coordinator asks the maintainer.** When a task needs the maintainer, the coordinator asks asynchronously, in
plain words, with a recommendation and what happens if nobody answers, and parks only the blocked work. It does not
bring engineering decisions or terms the maintainer would have to look up. Silence never grants spend, a change to
production or anything only the maintainer can do.

Routine engineering choices within scope belong to the coordinator. Record the reason for any test expectation, baseline or
skill version change. Destructive production actions (deleting worlds, data, releases or backups) need the maintainer's
explicit yes. Agents never change permission settings, secrets or other projects' services.
Do not expose credentials in issues or ask the maintainer to paste them into chat.

## Lessons

Things this project learned the hard way. Each one is now a rule somewhere; this list keeps the reason.

- **A busy laptop is not a measurement instrument.** Arrival, latency and frame-rate numbers move several-fold with
  background load. Measure on a quiet machine, say which machine, and treat a timing bar you can't measure as
  unverified. Walks and the CDN walk are the machine-independent live checks.
- **Agent permissions are an onboarding problem.** Seats that compose absolute paths and chained commands get refused
  by their allowlist and give up. One relative command per call fixed it.
- **One board, one lock.** Work spread across many status documents and lease files caused scheduling mistakes. Issues
  and PRs are the one board; the release workflow's concurrency group is the one lock.
- **Context is a budget.** Long agent sessions get slower, costlier and less accurate. Hand large outputs to files, and
  start fresh sessions for new work.
- **Keep long-tail state out of agents' context.** Object state that is absent, distant or inactive must not grow what
  a Soul's agent reads each turn. Measure the bytes.
- **Docs drift unless the code is the authority.** Docs here describe the code; a PR that changes behaviour updates its
  doc, and reviewers check it.
