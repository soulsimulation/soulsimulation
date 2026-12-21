---
type: fix
---
A joined build raises a part with as many of its members as the part's entry says (`state.raise_crew`), each at a place of its own beside it, as it already carried one with as many as `carry_crew` says. Before, it sent two to raise any part, and one that takes four was never lifted. While too few members are free the build's wait, `member.crew-missing`, now names the part, how many it takes, how many the build has and how many more are to join.
