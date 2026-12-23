---
type: fix
---
A crew asked to carry its load to a point of another floor (through a doorway, up a stair) is now refused as it asks (`carry-goal-on-another-floor`) instead of walking to the door and being held there: nobody moves, the load stays held, and the words name the floor asked for and say what can be done where the load is (set it down, or carry it to a point of its own floor). A walk that meets a step onto another floor only once it runs is still held with `souls:crew-held-up`. A Soul walking alone is not affected.
