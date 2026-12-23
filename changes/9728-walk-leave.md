---
type: fix
---
A leave that walks before it lets go (a stage's and a lectern's `step_down`, a wardrobe's and a phone box's `step_out`) is done also when a creator removes the thing before that walk begins (#9728): the walk is left out and the body stays where it stands. Before, it ended with an error.
