---
type: fix
---
Both grids that find what stands on the ground keep a large thing apart, in larger cells, as the interest grid does; every answer is the same. An edit that writes a box or a surface on a thing with a length over 1 km is refused `edit.shape-too-large`, a new or changed kind whose drawn shape (`looks.shape`) has a length over 1 km or a stretch over ten times is refused `kind.invalid`, and the first things on an empty ground with no terrain may span 4 km together at most (`edit.off-ground`). A world that holds larger ones from before keeps them (#10471).
