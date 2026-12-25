# TRIAL, never merged: red.py <case>: takes one repair out, so that its row has to go red.
import re, sys
W, C = 'crates/worldd/src/answers.rs', 'crates/worldd/src/closed/operator.rs'
T = 'crates/worldd/tests/edit_served/operator.rs'
OFF = 'if !operator::acts(actor) {\n            return Ok(());\n        }\n        '
def lit(path, old, new, n=1): return (path, re.escape(old), new, n)
def judge(): return [(W, r'self\s*\.closed\s*\.open_to_operator\(actor, live\.tree\(\), effects, false\)\?;', '', 2)]
def spaced(old): return r'\s*'.join(re.escape(w) for w in old.split())
cases = {
  'refusal': [lit(W, 'Actor::Creator(id) if replica::operator::is(*id) => id,', 'Actor::Creator(id) if false && replica::operator::is(*id) => id,')],
  'edit': [lit(W, '                    if replica::operator::acts(e.actor) {\n                        unseen', '                    if false && replica::operator::acts(e.actor) {\n                        unseen')],
  'claims': [lit(C, 'if field == F_CLAIMS &&', 'if false && field == F_CLAIMS &&')],
  'undo': [lit(C, OFF + 'let by', OFF.replace('if !', 'if true || !') + 'let by')],
  'tick': [lit(C, OFF + 'match', OFF.replace('if !', 'if true || !') + 'match')],
  'rowlink': [lit(C, 'false => vec![row, tie],', 'false => vec![tie],')] + judge(),
  'tie': [lit(C, '        let ty = plain(ty);\n', '        if true {\n            return None;\n        }\n        let ty = plain(ty);\n')],
  'tielink': [lit(C, 'true => vec![tie],', 'true => Vec::new(),')] + judge(),
  'turned': [lit(C, 'out.push(Write::Tie(ty.as_str(), ends.map(&at)));', 'let _ = (ty, ends);')],
  'unlinked': [lit(C, 'out.push(Write::Tie(ty.as_str(), ends.map(end)));', 'let _ = (ty, ends, end);')],
  'locks': [lit(C, '|| self.rights.locks(kind, field)', '|| false && self.rights.locks(kind, field)')],
  'defined': [lit(C, 'let mut all = self.clone();', 'let mut all = self.clone();\n        if true {\n            return all;\n        }')],
  'newkept': [(C, spaced('Write::Field(At::New(kind), field, _) =>'), 'Write::Field(At::New(_), ..) if true => None,\n            Write::Field(At::New(kind), field, _) =>', 1)],
  'written': judge(),
  # V's three of the third reading, and its first should
  'bodymoved': [lit(C, 'out.extend([Write::Itself(at(*node)), Write::Into(at(pose.frame.node))]);', 'out.extend([Write::Into(at(pose.frame.node))]);')],
  'bodyback': [(C, spaced('Write::Comes(kind, _) if plain(kind) == BODY =>'), 'Write::Comes(kind, _) if false && plain(kind) == BODY =>', 1)],
  'bodywhole': [(C, spaced('|| plain(kind) == BODY {'), '{', 1)],
  'held': [lit(C, 'let right = of_a_body(tree, id)', 'let right = is_body(tree, id)')],
  'handout': [lit(C, 'up(tree, id).any(|id| is_body(tree, id))', 'is_body(tree, id)')],
  'group': [lit(C, 'Write::Itself(At::There(id)) if is_group(tree, *id)', 'Write::Itself(At::There(id)) if false && is_group(tree, *id)')],
  'bodyof': [(C, spaced('Write::Tie(ty, _) if plain(ty) == BODY_OF'), 'Write::Tie(ty, _) if false && plain(ty) == BODY_OF', 1)],
  'bodykind': [(C, spaced('node.is_some_and(|n| plain(n.kind().as_str()) == BODY) || soul_of(tree, id) != id'), 'let _ = node; soul_of(tree, id) != id', 1)],
  'bodyaway': [lit(C, 'Change::Remove { node } => out.push(Write::Itself(at(*node))),', 'Change::Remove { .. } => {}')],
  'locknumbers': [(C, spaced('self.locks .entry(plain(kind).to_owned()) .or_default() .insert(n);'), 'self.locks.insert(plain(kind).to_owned(), BTreeSet::from([n]));', 1)],
  'bodyend': [(C, spaced('.or_else(|| ends.iter().any(body).then_some(RIGHTS))'), '', 1)],
  'hand': [lit(C, 'Write::Into(At::There(id)) => of_a_body(tree, *id).then_some(RIGHTS),', 'Write::Into(At::There(_)) => None,')],
  'entrywritten': [lit(C, '[borrows.clone(), to.and_then(entry)]', '[borrows.clone(), None::<String>]')],
  # No repair out, but the first look, at the operations as asked: the second alone has to stop all of them, in
  # whichever words. The rows then ask only that each is refused.
  'firstlook': [(C, r'if let Some\(name\) = asked\(op, &placed\)', 'if false && let Some(name) = asked(op, &placed)', 1),
                (T, r'\(got\.kind, got\.reason\.as_str\(\)\),\s*\(2, says\),', '(got.kind, ""), (2, ""),', None),
                (T, r'let says = \(got\.kind, got\.reason\.as_str\(\)\);\s*assert_eq!\(says, \(2, "operator\.rights"\)', 'println!("SAID {}: {} {}", $what, got.kind, got.reason); assert_eq!(got.kind, 2', 1),
                (T, r'assert!\(got\.detail\.contains\("nothing was changed"\), "\{got:\?\}"\);', 'println!("SAID {what}: {} {}", got.kind, got.reason);', None)],
}
for path, old, new, n in cases[sys.argv[1]]:
    s = open(path).read()
    # A change of the rows themselves: only in the one that is run.
    at = s.index('async fn an_operator_lets_nobody') if path == T else 0
    found = len(re.findall(old, s[at:]))
    assert found == n or n is None and found, (path, old, found)
    open(path, 'w').write(s[:at] + re.sub(old, lambda _: new, s[at:]))
