---
type: fix
---
A world whose disk is slow takes connections sooner after a start: the files it writes first are written at the same time, not one after another.
