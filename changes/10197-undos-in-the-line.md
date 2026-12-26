---
type: fix
---
A creator's undos and redos wait for their check in the same line as edits, 8 at a time. One sent while 8 wait is refused at once by `edit.checker-busy`, with nothing of it kept, and can be sent again.
