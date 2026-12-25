# TRIAL, never merged: red.py <case>: takes one repair out, so that its row has to go red.
import sys
W, C = 'crates/worldd/src/answers.rs', 'crates/worldd/src/closed/operator.rs'
G, U = 'crates/gatewayd/src/operator.rs', 'crates/gatewayd/src/uploads.rs'
P, O = 'crates/directoryd/src/pairing/account.rs', 'crates/directoryd/src/accounts/operators.rs'
J = '|live, effects| {\n%sself.closed.open_to_operator(actor, live.tree(), effects)?;\n'
def judge(): return [(W, J % (' ' * n), '|live, effects| {\n') for n in (32, 28)]
cases = {
  'refusal': [(W, 'Actor::Creator(id) if replica::operator::is(*id) => id,', 'Actor::Creator(id) if false && replica::operator::is(*id) => id,')],
  'edit': [(W, '                    if replica::operator::acts(e.actor) {\n                        unseen', '                    if false && replica::operator::acts(e.actor) {\n                        unseen')],
  'claims': [(C, 'if field == F_CLAIMS &&', 'if false && field == F_CLAIMS &&')],
  'undo': [(C, '        if !operator::acts(actor) {\n            return Ok(());\n        }\n        let by', '        if true || !operator::acts(actor) {\n            return Ok(());\n        }\n        let by')],
  'tick': [(C, '        if !operator::acts(actor) {\n            return Ok(());\n        }\n        match', '        if true || !operator::acts(actor) {\n            return Ok(());\n        }\n        match')],
  'rowlink': [(C, '(!bare).then(||', '(false && !bare).then(||')] + judge(),
  'tielink': [(C, 'row.flatten().or_else(|| by.tie(ty.as_str()))', 'row.flatten()')] + judge(),
  'tie': [(C, '        let ty = plain(ty);\n', '        if true {\n            return None;\n        }\n        let ty = plain(ty);\n')],
  'turned': [(C, 'false => by.tie(ty.as_str()),\n                },\n                Change::Unlink', 'false => None,\n                },\n                Change::Unlink')],
  'unlinked': [(C, 'false if ends.iter().any(goes) => None,', 'false if ends.iter().any(goes) || true => None,')],
  'locks': [(C, 'right.then_some(RIGHTS)', '(false && right).then_some(RIGHTS)')],
  'defined': [(C, 'let mut all = self.clone();', 'let mut all = self.clone();\n        if true {\n            return all;\n        }')],
  'newkept': [(C, 'let kept = fields.keys()', 'let kept = false && fields.keys()')],
  'written': judge(),
}
for path, old, new in cases[sys.argv[1]]:
    s = open(path).read()
    assert s.count(old) == 1, (path, old, s.count(old))
    open(path, 'w').write(s.replace(old, new))
