# A Claude Code chat as a Soul's body, over hours

[`claude-code.mjs`](claude-code.mjs) (#7213) runs one Claude Code chat (headless, resumed each turn) as the body of recipe B
of [the automation contract](https://github.com/soulsimulation/soul/blob/main/docs/automation-contract.md) on a local world with
fake world minds: an owner's message every 30 minutes, a wake rule each hour, and per turn the tokens in, tokens read from
cache, cost, seconds to the first command and acts in one call, folded by hour. It stops at `--max-usd`.

```
node tools/client-eval/harness/claude-code.mjs run --dir .local/<fresh> --soul-src <soul checkout, kit fetched>
```

[`claude-stand-in.mjs`](claude-stand-in.mjs) as `--bin` runs it with no model.

The harness kit itself (does an agent app keep a Soul answered through `next`?) and the harnesses it tests measure the client
alone, so they live in soul, `tools/client-eval/harness/`. Its `claude-code.mjs` is another tool: Claude Code under that kit.
The results, per harness, are in section 5 of the contract and in `help harnesses`.
