<!--
Required (docs/process/agent-workflow.md#pr-body): the issue link, a one-line summary (the first two lines below) and a
link to the `ci` run, which you add yourself. Also asked for (AGENTS.md): the evidence for each acceptance criterion; the
headings below are the usual way to give it. No check stops a merge over it: `proof-ok` always passes and reads none of
this, the reviewer does. The merge train holds T3, T4 and the policy pages for the maintainer. `node tools/proof/acceptance.mjs check --body <file>`
gives advice on the text. No check on GitHub reads it for device details (paths, hosts, addresses), so run
`node tools/proof/publication.mjs <file>` on it before you post it.
How to fill the rest: .claude/skills/journal/SKILL.md. Clips and images are links (tools/proof/upload.mjs), never
files in the tree.
-->
Closes #

<!-- One-line summary of the change. -->


## Problem

<!-- Who is affected and what is wrong or missing, in one to three sentences. Link the issue: Closes #123 -->

## Acceptance

<!-- Copied from the issue, where it was written before the work. Keep the ids. For each criterion:
       - [x] **A1** <criterion> — evidence: <clip or image link at 0:07 | proof.json | `command` -> result>
       - [ ] **A2** <criterion> — unmet: <what happened>          (honest; reported as advice)
       - [ ] **A3** <criterion> — deferred: #<follow-up issue>    (moved out of this PR, never silently dropped) -->
- [ ] **A1**

## Proof

Tier: T?
<!-- `node tools/proof/tier.mjs` prints the computed tier; a tier:Tn label can raise it. One line per clip or image:
     the journey, world template, viewport, duration, commit, and the moment the change is visible.
     An entry (content/kinds): the `pnpm entry prove <family>` verdict and its sheets (.claude/skills/entry/SKILL.md). -->
- proof.json:
- clips: <!-- an uncut, real-speed clip when the change is visible: explicit Full-resolution video links + dimensions/duration; reduced GIF previews are pointers only -->
- images:

## Self-audit

<!-- What you checked, what failed on the way, and what this costs elsewhere. "none" is an answer; blank is not. -->
- **Checks run**: <!-- `command` -> result, one per line; checks you could not run are listed as unverified.
  A library def added or revised: the budget tests (core-kit/library.test.ts, conformance catalogue-checks) and conformance. -->
- **Failed attempts**: <!-- kept with their evidence, never deleted -->
- **Long tail / externalities**: <!-- cost to everything else: payload or context bytes with the feature absent,
  distant and in use; idle work; extra wakeups or events; unrelated journeys still working -->
- **Known limits**:
- **Docs**: <!-- the docs that describe changed behaviour, updated here, or "none needed" and why -->

## Changelog

<!-- A changes/<pr-or-slug>.md fragment (changes/README.md), or the no-changelog label. -->

## Risk

<!-- What could break, who would notice, how to roll back. T3+: why the playtest covers it. -->
