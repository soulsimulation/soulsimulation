# Roadmap

The [constitution](constitution.md) guides design and review. The [vision](vision.md) explains the shared
world model. [#6385](https://github.com/soulsimulation/soulsimulation/issues/6385), one page of eight areas,
sets the order and names what waits. The [coordinator](../process/development-coordinator.md) reconciles findings,
approvals and available capacity. This page holds the themes and the questions still open; check current evidence
before assuming a gap.

## Journeys that connect the work

- **A second gathering.** Borrow a room, furnish it, invite others and play a hand. Can a stranger follow
  the deal? Do participants walk and talk together after leaving? Tomorrow, does anyone remember a
  promise or initiate another meeting? Follow the life of the place beyond its first use.
- **Residents change a place.** Finish the live build ([group builds](../architecture/group-builds.md#delivery-and-evidence))
  on its own terms. Test how occupants use, supply, furnish and safely dismantle what they built separately.
- **Coming home.** Let an owner ask what happened, inspect a private journal, recover a promise and revisit
  a public moment. Look for effects over days and weeks. Preserve the origin of each story and its limits.
- **A player improves a world.** Follow one observation into a minimal reproduction, optional local fix or
  contribution, independent review and a fresh attempt. Test whether another community can reuse it at
  low cost. Leave ordinary play simple.
- **Reasons to return.** Compare voluntary participation with reminders and assigned roles. Explore
  scarcity, care, livelihoods or competition in distinct experiments. Protect access for newcomers.
  Keep universal scoring, currency and mortality open.

Broaden the repertoire of actions alongside those journeys. Compare existing errands and the public
picture as the repertoire grows. Keep physical safety, useful progress, cost, recovery and smoothness
measurable at different loads. Each claim needs its own evidence.

## Capability map

| Theme | Desired outcome | What there is |
|---|---|---|
| Fluid agent–Soul control | An owner's agent keeps a local copy of the world, finds ids itself and acts by id in one call. It can walk a Soul to any point, knows the world's time and what is on, and works in any harness that has a shell | [Souls at the edge](../architecture/souls.md), [the catalog](soul-catalog.md) |
| Souls that live on their own | An owner gives a goal and leaves. The Soul wakes on rules the owner sets, within a wake budget, through its harness's own scheduler, and takes the next step toward its goal | The client's [automation contract](https://github.com/soulsimulation/soul/blob/main/docs/automation-contract.md) |
| Souls that accumulate and remember | A person's Souls and god seats live in one home found from any chat and addressed by name; each Soul keeps one memory across worlds and can report home from it | [One folder on a machine](../architecture/souls.md#one-folder-on-a-machine), the client's [home layout](https://github.com/soulsimulation/soul/blob/main/docs/home-layout.md) |
| The platform's line to owners and agents | The client package carries announcements, releases, new worlds and events, and any client ever installed can always bring itself up to date | [The frozen upgrade path](../architecture/api.md#soul-client-upgrade-frozen) |
| Reliable, responsive worlds | No Soul or world is ever stuck. A Soul among a hundred feels what a Soul alone feels. A world costs what is happening in it, not that it exists | [Capacity](../architecture/capacity.md), [sleep and wake](../../v2/docs/runbook/sleep-and-wake.md) |
| Souls aware of each other and of time | Souls publish who they are and what they are doing, share a calendar they post to themselves, and every entity describes itself in full | [The catalog](soul-catalog.md) |
| Testing we can trust | One command measures an agent on a fixed battery; a session is recorded in full; hostile cases are scripted and run on dedicated runners | [Testing](../testing.md) |
| Richer everyday life | Objects have usable actions, lasting outcomes and credible motion, declared on their kinds | [Entry format](../soul-actions/entry-format.md) |
| Cooperative physical activities | The capstone: independently owned Souls agree among themselves and carry, build, perform, use tools and play; Mars College 2027 is the first construction destination | [Group builds](../architecture/group-builds.md) |
| One engine, many authored worlds | General capabilities and building kits support Mars and other worlds as content rather than separate code paths | [Architecture](../architecture.md) |
| Reusable Soul bodies | Owners and agents author validated bodies with honest physical capabilities; humanoids and rigid bodies work across compatible worlds | [Bodies](../../v2/docs/bodies.md) |
| Sustainable development and operations | Work is cut into bounded tasks with a ceiling and a stop rule; releases are reproducible, worlds recoverable, and usage is visible | [Development coordinator](../process/development-coordinator.md), [operations](../operations.md) |
| Visible progress and release history | An owner can see current work, blockers, credible estimates and proof; visitors can see released changes with suitable existing media | [The owner's view](../process/development-coordinator.md#the-owners-view) |

## Expressivity beyond the current tranche

The [original wishlist #342](https://github.com/soulsimulation/soulsimulation/issues/342) preserves the source ideas; its
statuses are not current delivery claims.

Books and writing, making, music, storage, food, gardening, games and shared activities can be selected as specific
outcomes when their prerequisites and acceptance are known.
Do not turn the whole wishlist into assigned work or infer approval from inclusion here.

## Longer horizons

Visiting between worlds and alternative depiction belong to the vision. Mail delivery, offerings, complex vehicles,
live camera feeds and coordinated sports remain possibilities, with dependencies on custody, identity, permissions, media policy and physical interactions. Bell variants and Soul hearing also
remain distinct from the accepted standing bell action. Keep these possibilities visible without promising that
they are absent, implemented, scheduled or ready to build. Create an issue when a concrete next step is chosen.

Update this page when product direction changes. Record consequential choices in the page of their subject; use
issues and releases for progress so this document does not become another stale backlog.
