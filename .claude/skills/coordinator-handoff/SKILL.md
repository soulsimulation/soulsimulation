---
name: coordinator-handoff
description: Pause the Souls development coordinator and hand the running agenda to a fresh coordinator in any harness (Claude, Codex, other), or take one over. Use when Gene says to hand off, migrate, switch provider, or that usage is about to run out, or when a takeover prompt names this skill. Not for a first-time orientation; that is the fresh-session starter in docs/process/development-coordinator.md.
---

# Coordinator handoff

A handoff carries state, never rules: the rules live in `AGENTS.md`,
[development-coordinator.md](../../../docs/process/development-coordinator.md), the [constitution](../../../docs/design/constitution.md), and the plan issue (#6385). Start no new task from the moment the handoff begins.

0. **End your own loop first.** If you run under a self-scheduling loop (a `/loop`, a scheduled wakeup, a cron job
   or a timer that re-sends the coordinator prompt), cancel it now and arm none again; in Claude Code that is
   `ScheduleWakeup` with `stop: true`, then `CronList` and delete what is left. From here only your lanes' and
   background checks' own notifications wake you. A loop left armed wakes the old coordinator after the takeover,
   and two coordinators then write the same plan.
1. **Tell each lane to push and comment.** Send every lane (and the steward): "Handoff. Finish the step you are on,
   start nothing new, push your branch (a WIP commit if needed, never `git stash`) and comment on your issue with
   what is done and the exact next step. Don't stop a declared run between arms: finish or abandon it and say
   which. Then stop." Never cancel CI, a gate or a merge-train run to make the switch
   tidy; it keeps running and the successor reads its result.
2. **Rewrite the state page**, two pages at most: what needs the owner, the features and their state, changes of course, landing and release,
   holds, jobs that run on by themselves, the next step. Nothing goes only into a log.
3. **Compare it with reality:** open changes on both repositories, main, what is live, running jobs. Correct the page.
4. **Stop.** Confirm nothing is left that re-wakes you (step 0) and no lane is still writing (one that has not stopped is recorded as cut off, with its branch),
   then give the owner the takeover prompt and end the session:

   > You are the Souls coordinator. Start in a clean checkout of main. Read the priorities page, the state page, AGENTS.md and
   > docs/process/development-coordinator.md. Read no log whole. Check that the old coordinator and its lanes have stopped, then main, the open changes,
   > what is live and the usage; where a page and reality differ, correct the page. Tell the owner in fifteen lines: the priorities, where we are, what
   > needs them, what you would change about the route, and the first six features with zone, scene and limit. Ask for the pace. Start no lane before the answer.

**One writer per worktree.** The successor dispatches only after the previous coordinator and its lanes have
stopped. Two writers never share a worktree, a branch or the state file.
