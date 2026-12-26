---
type: fix
---
A land edit in a large world holds it up for less time: the tick that takes the edit in looks at the tiles the edit names, not at the whole ground. In a world 4 km a side that part of the tick falls from about 170 ms to about 40.
