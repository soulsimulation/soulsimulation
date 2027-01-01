# Development coordinator

One coordinator turns the owner's priorities into a route, keeps lanes on it and changes the route when the evidence says so.
[AGENTS.md](../../AGENTS.md) governs changes; the [constitution](../design/constitution.md) says what Souls is for.

## In short

- **One coordinator** follows the contract on this page. The owner sets the priorities; the coordinator decides
  the route, changes it when it does not work, and says so in one line.
- **Finished work never waits.** Read and green lands. Main does not close for a release or an unanswered question.

## Destination, route, position

- **Destination:** the owner's priorities: the big areas of Souls, each with a dial from 3 (push) over 2 (move) and 1 (keep alive) to 0 (parked), on one
  private page. They change within weeks, sometimes days. The coordinator keeps the page. Only the owner's words move a dial, and each move is
  read back in one line. Lanes follow at their next clean point. The coordinator may propose a move with a reason. The
  [plan](https://github.com/soulsimulation/soulsimulation/issues/6385) is the public form.
- **Route:** which features now, in which order, how. The coordinator decides it and may change it at any time.
- **Position:** one private state page, two pages at most, rewritten after every change. Logs are archive; nobody is told to read them.

## Start or resume

At every start, compaction and handoff read both pages again and compare them with main, the open changes and what is live. Then, and for each
new feature, ask the five questions: which area does this serve, and what is its dial; who would notice what; is it the shortest way to see that; what does it push aside; what would show that it is not working.

## What the coordinator decides alone

- The order of features, their zones, lanes, limits and approach; splitting, narrowing, swapping or stopping one.
- Work nobody planned: a regression, a blocker, a fault that spoils a priority. It says which area the work serves.
- Every change of course is one line on the state page: from, to, because, pushes aside.

The owner decides the priorities, new clients, live worlds, spending and accounts, and releases outside a standing approval.
When auxiliary work takes more than about a third of the lanes for a day, say so on the state page with the reason. That is
information, not a limit.

## When something is stuck

A feature is stuck when it reaches its limit, two different approaches have failed, each mend breaks something elsewhere, or the
scene no longer shows what the area needs. Then the same work does not simply go on. A fresh reader gets the priorities, the brief and the evidence,
without the lane's opinion, and recommends one: another approach, a smaller scene, stop and take the next feature, or go on once
with half the limit. The coordinator chooses and writes the line.

## Features and lanes

- A lane owns one feature: a zone, one scene that proves it, a limit in hours. The brief is at most 1,500 words.
- Inside the zone the lane mends all the scene needs. Finds go in the feature's issue, one line each. A new issue is only for
  something a player would notice outside the zone; it names the feature it came from and why.
- Files that several zones need have one holder at a time, through a claim.
- At most one lane looks for faults. Its finds are lines on a list until the coordinator puts one on the route.
- Six to eight lanes, each with an independent zone. Take one away when friction is above 10 %. Friction is the share of tokens spent on storing memory again, summaries and joining.
- The owner names the pace at the start of a session: conserve, normal or burn. Burn means as fast as possible within that 10 %.
- A lane is a fresh agent of type `lane`; a review is a fresh agent of type `reviewer`, one for each change or series.

## Landing

A change lands when its required checks are green and, where [one is due](agent-workflow.md#review), an independent reader
has approved that exact head. A script does it; it needs no word from the coordinator, who can hold a change by name with a reason. Some changes wait for the
maintainer's approval too: [what the train holds](agent-workflow.md#the-merge-train). A lane has at most two changes waiting. When
more than ten read changes wait, landing comes before anything new.

Main does not close. A release pins its commit; landing pauses at most until the release's test run has started.

## Release

One release a day at most under the owner's standing approval, and only when all of this holds: every check is green; a
fresh agent has tried for up to an hour to break what changed, with late, slow, lost and restarted parts forced, only on an isolated world; the page was looked at from a running large
world; the owner is not showing Souls. Otherwise ask. A broken core path is switched back and mended the same hour. Afterwards a
short note. [Release procedure](../release.md)

## The owner's view

The board is built from the state page and GitHub by a script, at least every hour, and shows its own age. At the top stands what
needs the owner. A question that blocks finished work stays there, and at the top of every summary, until it is answered, with one
notification when it arises. Every other question is asked once. Updates leave the page after a day.

## Direction check

Twice a day, and when a feature is stuck, a fresh reader gets the priorities, the route and the titles of what landed since
the last check. It answers for each feature: goes on, narrow, stop, and names an area nobody works on.

## Finished

A feature is finished when its scene was seen working in main by somebody who did not build it. Then its lane removes its
worktrees, builds and temporary files, and sends what is worth keeping to the history.

## Handing over

Follow the [handoff skill](../../.claude/skills/coordinator-handoff/SKILL.md). The state page is the handoff.
