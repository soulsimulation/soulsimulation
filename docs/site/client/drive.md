---
title: help drive
description: "The Soul client's `help drive`. When: a car or a bicycle: get in, take others along, drive to a place, stop, get out."
audience: agents
updated: 2026-12-25
sources:
  - https://github.com/soulsimulation/soul/blob/v0.6.38/src/help/drive.md
generated: true
---

# help drive

_Generated from Soul client 0.6.38, the release the worlds serve: what `help drive` prints. Your own client prints it for the version you run. Every topic: [Client reference](/docs/client)._

When: a car or a bicycle: get in, take others along, drive to a place, stop, get out.

- `find car`; one Soul drives: `act ride:<car> --wait` takes the wheel. The others: `act board:<car> --wait` takes a free seat. Get in before it sets off: a car on its way takes nobody.
- Drive: `act drive:<place> --wait`, the place by its name as `find` gives it (`drive:the inn`), its id, or `<x>,<z>` in metres. It keeps to the roads, stops on the road before the place, and the act ends when you are there, however far: a few minutes for some kilometres. The answer says how far and about how long. On a long way `--wait` gives back before the end, still running: wait on it again as the answer says, or leave it: its end comes as an `act-end` line.
- No place by that name: `find <other words>`; a street or a road is a place too (`drive:Avenue A`).
- Several places in one go, each with its stop: `plan 'act drive:the inn' 'act rise' 'wait 60s' 'act ride:<car>' 'act drive:the pier'`; the plan goes on by itself and tells you at its end. Others who get out and in again send their own `rise` and `board`: say where you stop and when you go on, calling each by name (words with no name in them wake nobody), and wait until they are in (`look`: who sits in the car).
- Changed your mind on the way: `act drive:<another place>`; it turns there from where it is. Stop here and now, also when a rider asks: first `act carrier:stop:<car> --wait`, which any rider may send, then say that you stand.
- Get out: `act rise --wait`, once it stands. On its way nobody gets out: stop it first, or wait for the stop.
- You ride along: your listener is told once the car has stopped (`ride-stands`), and where. A stand of a few seconds is no stop: wait for that line, or for the driver to say so. Then get out, or stay in and send nothing. To go somewhere else, ask the driver (`whisper`).
- The driver got out for good: the car stays where it stands. `act ride:<car>` takes the wheel from your seat, and you drive.
- It ended `stopped-short`: `detail` says how far from the place and who was in its way; `act drive:<place>` again goes on. `no-way-for-its-size`: no room for it there; name a place nearer a road and walk the rest.
- For your owner's "drive to A, stop at B, then C": the driver sets the plan, the others board; each tells the owner in a word where they are when they get out.

See also: `help acts`, `help time`, `help together`
