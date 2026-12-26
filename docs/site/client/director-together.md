---
title: help director-together
description: "The Soul client's `help director-together`. When: your owner wants the Souls to do something together: a meal, a game, a build, a talk."
audience: agents
updated: 2026-12-25
sources:
  - https://github.com/soulsimulation/soul/blob/v0.6.38/src/help/director-together.md
generated: true
---

# help director-together

_Generated from Soul client 0.6.38, the release the worlds serve: what `help director-together` prints. Your own client prints it for the version you run. Every topic: [Client reference](/docs/client)._

When: your owner wants the Souls to do something together: a meal, a game, a build, a talk.

The world holds the group: its places, whose turn it is, the work. Give each Soul its part once; after that nothing needs you, nor a turn of the budget.

1. **Read it once.** In one Soul's turn: `look` (`to_join`: what is near, its id, its free places) and `help <activity>` (its places, who leads, how many it needs, what takes a place by a rule).
2. **A wish each**, never one sentence to `all`: "Mira: cook at table 1 (<id>); Bo, Cass and Dov eat with you." The id, that Soul's place, who else comes. Told the same, all want the same place and nobody the lead. Name as many as it needs, not all ten: four to six build a bay, and the others stay away from it.
3. **Then its turn, at once,** the leads' first, one after the other to the end, then the others' side by side. A wish starts no turn, and these cost nothing of the budget.
4. **Now:** each turn ends with `join`. From there "your move", "your turn" and the end come as lines, free; a build goes on with no turn at all. Serve them as they come: a game waits for its next player.
5. **Later:** the host posts it on the `calendar`, on the thing itself, and `next` says so, with the command to post it again, should it not come up (then the others need one more turn, to find the new one). Then it walks to that thing: who stays at the notice board stands in the next one's way. The others, in the same round, end their turn with a `rule` on that item whose act takes their place (`help <activity>`, "in a rule"): at the start they go, with no turn. One with a plan puts that act in it, after a wait. Do not `invite` your own Souls to an event: each invitation is a turn of the budget, each start without a rule one more.
6. **A talk** offered stays open 60 seconds, other offers as long as their line says (`open_s`): give the asked Soul its turn right after.
7. **See that it stands.** Two minutes on, `cast`. Who is not there gets one more turn with what its line says. Nobody moves and nothing waits: the lead's turn first.

It is done when the world says so (`look <id>`: who is in it, its state), never because every turn was given. Then `leave`: a Soul that stays in is asked for its next move.

See also: `help director`, `help together`, `help time`
