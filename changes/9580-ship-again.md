---
type: fix
---
A world's backup is retried for real. When the bucket refused a file once, that file was noted as sent and never sent again unless it changed, although the log said it was being retried. It is now tried again until the bucket has it, and one file that keeps failing no longer holds up the others.
