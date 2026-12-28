// Test-only: spread into the environment of a CLI a test runs in a home it removes afterwards. Then wait for the child's
// 'close', not 'exit': it comes when the command and the feed check it started have both ended, and nothing writes in the home.
const PRELOAD = `--import=${JSON.stringify(new URL('./soul-own-children.preload.mjs', import.meta.url).href)}`;
export const OWN_CHILDREN = { NODE_OPTIONS: [process.env.NODE_OPTIONS, PRELOAD].filter(Boolean).join(' ') };
