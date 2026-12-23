---
type: fix
---
A world that starts again no longer sends every closed minute of its public history to its store once more. Each minute is stored under the hash of what it holds, so one that the store lists is there as it was made, and only what is missing is sent. The first start after this release still writes each minute once more, in worlds that are no fork, to put it under its hash.
