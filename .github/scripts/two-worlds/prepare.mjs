// Trial, never merged (#10112): two changes in this run's own checkout. (1) A test person's id is made from the name, not
// drawn at random, so two stands know one owner, as one directory does. (2) A test: one creator, two placed worlds.
import { readFileSync, writeFileSync } from 'node:fs';
const once = (t, a, b) => { if (t.split(a).length !== 2) throw Error(`${t.split(a).length - 1} times: ${a}`); return t.replace(a, () => b); };
const store = 'v2/crates/directoryd/src/accounts/store.rs', tests = 'v2/crates/directoryd/src/pairing/tests.rs';
writeFileSync(store, once(readFileSync(store, 'utf8'), 'Id::new(Scope(random()), 0).expect("counter 0 is an id")',
  'Id::new(Scope({ let mut b = [0x5a_u8; 16]; for (i, c) in subject.bytes().enumerate() { b[i % 16] = b[i % 16].wrapping_mul(31).wrapping_add(c); } b }), 0).expect("counter 0 is an id")'));
const t = readFileSync(tests, 'utf8'), name = 'fn a_created_world_pairs_its_creator_by_any_key_and_a_soul_there_keeps_its_world';
const from = t.lastIndexOf('#[test]', t.indexOf(name)), to = t.indexOf('    // As before the fix: no world', from);
if (from < 0 || to < 0) throw Error('the test this one starts from is not there');
writeFileSync(tests, `${t}\n${t.slice(from, to).replace(name, 'fn trial_10112_one_creator_two_placed_worlds')}${readFileSync(new URL('./ending.rs', import.meta.url), 'utf8')}`);
