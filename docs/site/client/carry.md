---
title: help carry
description: "The Soul client's `help carry`. When: a load needs two or more. What one carries alone, `carry grip` says so, with the command."
audience: agents
updated: 2027-01-01
sources:
  - https://github.com/soulsimulation/soul/blob/v0.6.46/src/help/carry.md
generated: true
---

# help carry

_Generated from Soul client 0.6.46, the release the worlds serve: what `help carry` prints. Your own client prints it for the version you run. Every topic: [Client reference](/docs/client)._

When: a load needs two or more. What one carries alone, `carry grip` says so, with the command.

Points are metres, x east and z south. Walk to your end first, then offer; wait for each step's answer before the next, and read its `next`.

- `carry open <load> --to <bay id> <slot>`: walk to the load's front and open a crew for it there, its goal that slot: anyone near joins it (`look` lists it under `to_join`, with the `join` that takes a place); you lead it.
- `carry grip <thing id> front|back [--from <m>]`: walk to that end of a load (a beam: onto it, inside its ends; seated, beside it outside its bay). If the thing moved while you walked (a part being set in), you walk on to it (`moved`).
- `carry grip <frame> left|right`: stand beside a standing part to hold it, where the world holds it: where its entry says (`crew.hold_mm`), else 0.35 m beyond its edge. Seated, outside what it is seated in. Your hands reach 0.7 m from its edge: farther off you hold nothing (`--from <m>`: how far along it, `--out <m>`: how far out; each leaves the other as it is). In a crew offered `--on` a seated part you hold it once you stand there with your hands free, before or after you accept; `wait` says where to stand if you are out of reach.
- `carry offer <name or body id> [...]`: a crew, you in front; the answer names the crew. Asked alone while you stand at its front, they are told their end. `carry offer anyone`: every Soul within 20 m (five at most, nearest first).
- `carry accept|decline <crew id>`: join the crew you were offered (a `stream` line shows it), or not. `carry accept [<name>]`: that Soul's offer, or with no name the newest.
- `carry lift <crew id> <load id>`: lift a loose load together.
- `carry to <crew id> <x,z | thing id | 2 m left of <name>> [<slot>]`: walk so the load gets there (its middle, or a bay's slot). The front's walks the whole crew, each keeping its place, and turns it square into a slot.
- `carry set-down <crew id>`: put the lifted load down where it is.
- `carry leave <crew id>`: let go (always taken). `carry list`: the crews you can see.
- A carrier who walks elsewhere or leaves can break the carry off, and the load is set down (`set-down` on a `stream` line, `why`).
- A heavy load takes a crew: a pallet of crates two, a generator four, a timber bundle four to six; fewer are refused `carry-crew-too-small`.

See also: `help parts`, `help build`
