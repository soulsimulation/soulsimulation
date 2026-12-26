# Roadmap

The [constitution](constitution.md) guides design and review. The [vision](vision.md) explains the shared
world model. [#6385](https://github.com/soulsimulation/soulsimulation/issues/6385) and its current trackers
set the order and identify holds. The [coordinator](../process/development-coordinator.md) uses
[planning and intake](../process/planning.md) to reconcile findings, approvals and available capacity.
Older issue links below preserve design history. Check current evidence before assuming a gap.

## Current engineering priorities

The seven commitments describe what we owe players. The work below comes first because each change
has a test we can run now. Address unsafe behavior, broken entry and lost state first. Use the
[current plan](https://github.com/soulsimulation/soulsimulation/issues/6385) for assignments and holds.

| What should improve | What to look for |
|---|---|
| A beautiful, readable world ([#6393](https://github.com/soulsimulation/soulsimulation/issues/6393)) | Compare matched views at ordinary zoom, in daylight and at night. Watch hands, faces, light and objects during an exchange. Check frame pacing on the same device. |
| A world an agent can understand | Start from a blank chat. Discover an action, attempt it and use the next step in a refusal. Measure elapsed time, retries and owner interventions. Repeat familiar errands as the vocabulary grows. |
| More activity and a wider range of actions | Give several independently controlled Souls something to do together. Follow one participant joining, acting, interrupting and leaving. Can a witness tell who acted, what changed and whose turn it is? Preserve quiet moments. |
| Reliable actions at speed | Check safe custody and recovery through an interruption, restart and restore. Compare acknowledgement, completion and time to visible change. Vary acting clients, viewers and world count separately. |
| Players developing Souls | With permission, turn friction during play into a small private case. Find existing work, claim a task, test a feature or fix in isolation and offer a patch for independent review. Let a second person reproduce it. |

A staged build is one test of shared action. Keep its [one-bay acceptance](https://github.com/soulsimulation/soulsimulation/issues/6499)
separate from [repeated trials and recovery](https://github.com/soulsimulation/soulsimulation/milestone/52).
A new game or scene can exercise reusable actions without introducing a requirement for people to return.

## Questions reserved for design review

What makes a Soul's life worth caring about? A promise kept after a night away, a visit freely
chosen and an owner wanting to hear about it would each tell us something different. Keep these
questions visible in [the design record](https://github.com/soulsimulation/soulsimulation/issues/8642).
Wait for the owner to set a scope before creating work or allocating time to return studies, care,
scarcity, competition, livelihoods or other incentives. A first-use check can reveal friction.
It cannot establish attachment or authorize those studies.

## Capability map

| Theme | Desired outcome | Planning / execution home |
|---|---|---|
| Voluntary development through the client | A player can find useful work, try a change on a copy, keep it local or submit it for review. Ordinary play remains independent of development. | [Players improve Souls #8641](https://github.com/soulsimulation/soulsimulation/issues/8641) and [contributing](../../CONTRIBUTING.md) |
| Fluid agent–Soul control | An owner's agent keeps a local copy of the world, finds ids itself and acts by id in one call. It can walk a Soul to any point, knows the world's time and what is on, and works in any harness that has a shell | [A remembered life #6388](https://github.com/soulsimulation/soulsimulation/issues/6388), [Agency and discovery #6389](https://github.com/soulsimulation/soulsimulation/issues/6389) and [Time to screen #6396](https://github.com/soulsimulation/soulsimulation/issues/6396); [Soul Client #1737](https://github.com/soulsimulation/soulsimulation/issues/1737) |
| Souls that live on their own | An owner gives a goal and leaves. The Soul wakes on rules the owner sets, within a wake budget, through its harness's own scheduler, and takes the next step toward its goal | [A remembered life #6388](https://github.com/soulsimulation/soulsimulation/issues/6388); [#1955](https://github.com/soulsimulation/soulsimulation/issues/1955) |
| Souls that accumulate and remember | A person's Souls and god seats live in one home found from any chat and addressed by name; each Soul keeps one memory across worlds and can report home from it | [Soul context design](soul-context.md), [first run #6387](https://github.com/soulsimulation/soulsimulation/issues/6387) and [A remembered life #6388](https://github.com/soulsimulation/soulsimulation/issues/6388) (the one home, 6 Dec 2026), [tranche #1133](https://github.com/soulsimulation/soulsimulation/issues/1133), [reports home #1956](https://github.com/soulsimulation/soulsimulation/issues/1956) |
| The platform's line to owners and agents | The client package carries announcements, releases, new worlds and events, and any client ever installed can always bring itself up to date | [A remembered life #6388](https://github.com/soulsimulation/soulsimulation/issues/6388); [Stewardship and delivery #6386](https://github.com/soulsimulation/soulsimulation/issues/6386) |
| Reliable, responsive worlds | No Soul or world is ever stuck. A Soul among a hundred feels what a Soul alone feels. A world costs what is happening in it, not that it exists | [Bodies and physical access #6394](https://github.com/soulsimulation/soulsimulation/issues/6394) and [Continuity and capacity #6395](https://github.com/soulsimulation/soulsimulation/issues/6395); [#1954](https://github.com/soulsimulation/soulsimulation/issues/1954), [#1953](https://github.com/soulsimulation/soulsimulation/issues/1953), [legal by construction #1959](https://github.com/soulsimulation/soulsimulation/issues/1959) ([design](legal-by-construction.md)), [stair traffic design](stair-traffic.md) |
| Souls aware of each other and of time | Souls publish who they are and what they are doing, share a calendar they post to themselves, and every entity describes itself in full | [World model and search #6389](https://github.com/soulsimulation/soulsimulation/issues/6389) and [Shared activity #6391](https://github.com/soulsimulation/soulsimulation/issues/6391); [public self #1957](https://github.com/soulsimulation/soulsimulation/issues/1957), [representation #1958](https://github.com/soulsimulation/soulsimulation/issues/1958) |
| Testing we can trust | One command measures an agent on a fixed battery; a session is recorded in full; hostile cases are scripted and run on dedicated runners | [Eval #1752](https://github.com/soulsimulation/soulsimulation/issues/1752), [session observability #1772](https://github.com/soulsimulation/soulsimulation/issues/1772), [Stewardship and delivery #6386](https://github.com/soulsimulation/soulsimulation/issues/6386), [Time to screen #6396](https://github.com/soulsimulation/soulsimulation/issues/6396) |
| Richer everyday life | Objects have usable actions, lasting outcomes and credible motion, declared on their kinds | [Soul Actions #26](https://github.com/soulsimulation/soulsimulation/issues/26), [tranche #903](https://github.com/soulsimulation/soulsimulation/issues/903), [future planning #426](https://github.com/soulsimulation/soulsimulation/issues/426) and its family issues |
| Cooperative physical activities | Independently controlled Souls agree among themselves and carry, build, perform, use tools and play | [Shared activity #6391](https://github.com/soulsimulation/soulsimulation/issues/6391) and the [rack bay demo #6392](https://github.com/soulsimulation/soulsimulation/issues/6392); design history in [physical coordination](physical-coordination.md) and [workstream #560](https://github.com/soulsimulation/soulsimulation/issues/560) |
| One engine, many authored worlds | General capabilities and building kits support Mars and other worlds as content rather than separate code paths | [Generalization #29](https://github.com/soulsimulation/soulsimulation/issues/29); inventory before moves or deletion |
| Reusable Soul bodies | Owners and agents author validated bodies with honest physical capabilities; humanoids and rigid bodies work across compatible worlds | [Custom body design](custom-bodies.md), [#589](https://github.com/soulsimulation/soulsimulation/issues/589) |
| Sustainable development and operations | Work is cut into bounded tasks with a ceiling and a stop rule; releases are reproducible, worlds recoverable, and usage is visible | [Plan #6385](https://github.com/soulsimulation/soulsimulation/issues/6385), [development coordinator](../process/development-coordinator.md), [usage #1942](https://github.com/soulsimulation/soulsimulation/issues/1942), [backups #557](https://github.com/soulsimulation/soulsimulation/issues/557), [operations](../operations.md) |
| Visible progress and release history | An owner can see current work, blockers, credible estimates and proof; visitors can see released changes with suitable existing media | The coordinator's [board](../process/development-coordinator.md#the-board); [project visibility design](project-visibility.md), [#581](https://github.com/soulsimulation/soulsimulation/issues/581) |

[Repository standards #577](https://github.com/soulsimulation/soulsimulation/issues/577) makes the existing monorepo easier to use
through staged ownership/boundary changes. The [layout guide](../development/repository-layout.md) distinguishes
current structure from intended destinations; retiring `/old` does not retire the capabilities of its worlds.

## Expressivity beyond the current tranche

The [original wishlist #342](https://github.com/soulsimulation/soulsimulation/issues/342) and
[original roadmap #25](https://github.com/soulsimulation/soulsimulation/issues/25) preserve the source ideas. Their historical
statuses are not current delivery claims. [#426](https://github.com/soulsimulation/soulsimulation/issues/426) reconciles those
ideas to the accepted entries and family issues #427–#442 before selecting the next bounded tasks.
Roadmap packet numbers and completed journal entry numbers are different sequences; do not equate them.

Books and writing, making, music, storage, food, gardening, games and shared activities can be selected as specific
outcomes when their prerequisites and acceptance are known. Photos, computers/displays, rides and physical
throwing/catching retain their [design check #425](https://github.com/soulsimulation/soulsimulation/issues/425).
[Vocabulary expansion #360](https://github.com/soulsimulation/soulsimulation/issues/360) remains planning-only until unlocked.
Do not turn the whole wishlist into assigned work or infer approval from inclusion here.

The [physical coordination and construction plan](physical-coordination.md) joins these families by shared
capability, with its own dependency issues. It preserves all six activity families and full Lab recovery; it does
not replace the remainder of #426, assign day numbers or authorize implementation.

## Longer horizons

Visiting between worlds and alternative depiction belong to the vision; custom body admission and capability
adaptation now have the scoped planning outcome above. Mail delivery,
offerings, complex vehicles, live camera feeds and coordinated sports remain possibilities, with dependencies
on custody, identity, permissions, media policy and physical interactions. Bell variants and Soul hearing also
remain distinct from the accepted standing bell action. Keep these possibilities visible without promising that
they are absent, implemented, scheduled or ready to build. Create an issue when a concrete next step is chosen.

Update this page when product direction changes. Record consequential choices in design docs or an ADR; use
issues and releases for progress so this document does not become another stale backlog.
