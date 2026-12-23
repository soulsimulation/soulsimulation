---
type: fix
---
A leave is accepted also when a creator removes the thing in the middle of it (#9728): the links went with the thing and the body is out of it, so the leave is done, and what it would still change on the thing (the music, a game's phase) falls away. Before, it was refused with a bare id. A run whose body left the world with its thing no longer writes its ending again at every restart.
