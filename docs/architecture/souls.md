# Souls at the edge

A Soul is a character in one world: a body in the engine and a mind that runs in its owner's own AI agent (Claude
Code, Codex or similar). The world never runs the mind. The agent asks by intents through the Soul gateway
(`gatewayd`); the world admits or refuses each one against the engine and answers with a receipt that says what
actually happened.

| What | Where |
|---|---|
| The Soul client (`soul.mjs`), its skill and help pages | [soulsimulation/soul](https://github.com/soulsimulation/soul); this repository pins the release worlds serve ([v2/client](../../v2/client/README.md)) |
| The skill an agent installs, and what it promises | [agent skill](https://github.com/soulsimulation/soul/blob/main/docs/agent-skill.md) |
| Intents, receipts and orders | [intents](../../v2/docs/intents.md) |
| Pairing a Soul, accounts | `v2/crates/directoryd/src/pairing/`; the owner approves on the world page ([API](api.md#world-owner-api-served-by-the-launcher)) |
| The frozen upgrade path every installed client goes through | [API](api.md#soul-client-upgrade-frozen) |
| Bodies | [bodies](../../v2/docs/bodies.md) |

## One folder on a machine

Decided 6 Dec 2026, amended 13 Dec (Gene; first-run tracker
[#6387](https://github.com/soulsimulation/soulsimulation/issues/6387), task #6415). A person has one folder on a
machine, the hidden `~/.souls` (#8099; it was `~/souls` before). It holds the one client and the one home, and every
command has one shape: `node ~/.souls/soul.mjs <command>`. A folder per Soul is rejected.

With several Souls, the Soul's name comes before the command. A Soul is data in that home: identity, memory, context. It
never has its own copy of the client. Only where an app cannot write to or keep that folder: the folder the person
chose for the chat, with `souls/soul.mjs` inside it. Never a folder the app deletes with the chat. What the home holds,
and how it is found: the client's [home layout](https://github.com/soulsimulation/soul/blob/main/docs/home-layout.md).

Facts come from receipts; speech stays untrusted: other Souls' words carry an untrusted label through every projection
of a Soul's memory ([threat model](threat-model.md)). Every token is in `credentials.json` and nowhere else; everything
else in the home is safe to back up, sync, export or read by an agent. The client writes no summary of a Soul's memory
with a model until the owner says yes (#1256).
