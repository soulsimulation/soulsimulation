// Test-only preload, given to a CLI under test by OWN_CHILDREN (soul-own-children.mjs). A command may start a detached,
// unref'd feed check (`news --fetch`) that keeps writing the test's home after the command exits. Here such a child is
// attached and holds the command's stderr open, so the fixture's 'close' means both are done. Every other child stays as the
// CLI starts it: `serve` is meant to outlive its command.
import childProcess from 'node:child_process';
import { syncBuiltinESMExports } from 'node:module';

const spawn = childProcess.spawn;
childProcess.spawn = function ownedSpawn(file, args, opts) {
  if (!Array.isArray(args)) { opts = args; args = []; }
  // Its JSON stays out of the command's stdout; stderr alone holds the fixture's pipe open.
  if (opts?.detached && opts.stdio === 'ignore') opts = { ...opts, detached: false, stdio: ['ignore', 'ignore', 'inherit'] };
  return spawn.call(this, file, args, opts);
};
syncBuiltinESMExports();   // the named `spawn` import of an ES module reads the patched one too
