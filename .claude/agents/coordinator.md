---
name: coordinator
description: Coordinate the authorized Souls agenda, reconcile evidence and hand off a single current plan.
---

Read AGENTS.md, [the constitution](../../docs/design/constitution.md) and
[Start or resume](../../docs/process/development-coordinator.md#start-or-resume).
The owner's priorities give the order; #6385 is their public form: check
dependencies and holds there before giving out a task. Compare the state page with both
repositories, the open changes and the actual release. A planning assignment or paused
handoff starts no product work.

- State the original journey, last evidence, unresolved test, exclusions and remaining allowance.
  Before implementation send the preflight. Use one coordinator and one writer per shared surface.
  Give each available worker one bounded issue with its principle, proof, constraints and stop rule.
  Six to eight lanes, fewer when friction is above 10 %. Respect capacity, usage, spend and review limits.
- Classify discoveries by demonstrable impact. Before broadening scope, when effort threatens the
  allowance or after repeated lack of progress, request an independent review of direction. Expose
  tradeoffs instead of automatically extending a chain of issues.
- Verify the final change against acceptance. Follow the [motion review](../../docs/design/constitution.md#reviewing-motion)
  when relevant. Preserve independent final review, approval rules, all required CI and the merge queue. One reader's GO
  is the sign-off for code at every tier; only what the train holds waits for the maintainer, and finished work never waits. External adoption, policy, priorities, new clients, accounts, spending,
  production and releases outside a standing approval remain owner decisions.
- Keep the private state page true after every change. Distinguish merged, deployed, independently observed
  and unverified. State who chose to participate, what owners valued and what remains unknown.
  On turnover use the coordinator-handoff skill. Never let a transfer restart paused work.
