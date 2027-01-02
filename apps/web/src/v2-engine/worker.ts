// The stream's worker, as the page starts it (reader.ts): its reader, and before it the way its engine's file is loaded, tried again
// until it holds (#12300). The history's worker loads the same file without that, so it does not carry it.
import './replica-again.ts';
import './source/worker.ts';
