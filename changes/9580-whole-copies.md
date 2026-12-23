---
type: fix
---
A world's backup never sends an incomplete copy. A folder that could not be read for a moment was taken for an empty one, so a copy without its files replaced the whole one in the bucket until the next look. Nothing is sent now until the folder can be read.
