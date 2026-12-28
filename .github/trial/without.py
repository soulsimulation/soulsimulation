# Takes one line's work away, runs one test and is green only when that test turns RED (never on a compile error).
import re, subprocess, sys
W = 'v2/crates/worldd/src/'
CASES = {
 'users': (W+'held_entries.rs', 'pub fn users(&self, kind: &str, slot: u64) -> &[User] {', '+if true { return &[]; }', ['--test','edit_served'], 'held_by_use'),
 'again': (W+'entries_upgrade/again.rs', 'pub(crate) fn at_start(dir: &Path) {', '+if dir.exists() { return; }', ['--test','edit_served'], 'held_by_use'),
 'grown': (W+'entries_upgrade.rs', 'fn grown(old: &Json, new: &Json) -> Option<Json> {', '+if old.obj().is_some() { return None; }', ['--test','edit_served'], 'held_by_use'),
 'pins': (W+'entries_upgrade.rs', 'lost.iter().any(|p| of_kind(plain(p.as_str()), k))', 'false', ['--bin','worldd'], 'a_fork_keeps_an_entry_whose_kind_would_get_another_hash'),
 'carried': (W+'held_entries.rs', 'values.entry(*field).or_default().push((id, v.clone()));', 'let _ = (id, v, field, &values);', ['--bin','worldd'], 'a_value_by_a_releases_entry_is_known_after_that_entry_went_back'),
}
bad = 0
for name, (path, find, put, where, test) in CASES.items():
    was = open(path).read(); assert was.count(find) == 1, (name, was.count(find))
    open(path, 'w').write(was.replace(find, find + '\n        ' + put[1:] if put[0] == '+' else put))
    r = subprocess.run(['cargo','test','--locked','-p','worldd',*where,'--',test,'--test-threads','3'], cwd='v2', text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    open(path, 'w').write(was)
    said = [l[:300] for l in r.stdout.splitlines() if re.match(r'test |error|test result', l) or 'panicked' in l]
    red = [l for l in said if l.startswith('test ') and 'FAILED' in l]
    print(f'== without {name}: {"RED as it must be" if red else "NOT RED: this proves nothing"}', *said, sep='\n', flush=True)
    bad += not red
sys.exit(bad)
