---
type: feature
issue: 11578
---
A local world that stays has a third command beside `soul` and `god`: `<folder>/rule on <name>` checks a rule of your own, for the weather, for paces or for acts, switches it on, waits until the world goes by it, and says in one line what it does; of the weather also what it is now and when it is next another. `<folder>/rule off` ends it. A rule that fails its check is never switched on, and the command says which check and what to do. A friend's rule is one `.wasm` file: `<folder>/rule look <file>` says what it may do and what it will do, and switches nothing on (#11578).
