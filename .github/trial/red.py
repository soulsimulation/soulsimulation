# TRIAL, never merged: red.py <case>: takes one repair out, so that its row has to go red.
import sys
W, C = 'crates/worldd/src/answers.rs', 'crates/worldd/src/closed/operator.rs'
G, U = 'crates/gatewayd/src/operator.rs', 'crates/gatewayd/src/uploads.rs'
P, O = 'crates/directoryd/src/pairing/account.rs', 'crates/directoryd/src/accounts/operators.rs'
cases = {
  'refusal': (W, 'Actor::Creator(id) if replica::operator::is(*id) => id,', 'Actor::Creator(id) if false && replica::operator::is(*id) => id,'),
  'edit': (W, '                    if replica::operator::acts(e.actor) {\n                        unseen', '                    if false && replica::operator::acts(e.actor) {\n                        unseen'),
  'claims': (C, 'if field == F_CLAIMS &&', 'if false && field == F_CLAIMS &&'),
  'undo': (C, '        if !operator::acts(actor) {\n            return Ok(());\n        }\n        let made', '        if true || !operator::acts(actor) {\n            return Ok(());\n        }\n        let made'),
  'tick': (C, '        if !operator::acts(actor) {\n            return Ok(());\n        }\n        match', '        if true || !operator::acts(actor) {\n            return Ok(());\n        }\n        match'),
  'removed': (U, '({state}) removed by {}",\n        crate::operator::whose(actor)', '({state}) removed{}",\n        ""'),
  'days': (P, 'if found.2.is_some() && at >=', 'if false && found.2.is_some() && at >='),
  'older': (P, 'true => operator_hash(&token)', 'true => hash(&token)'),
  'web': (O, """        (None, t) => {
            let login""", """        (None, t) if t.is_none_or(|t| !t.starts_with("sacct_")) => match crate::pairing::route::signed_in(app, t, &b) {
            Ok(account) => operators(store).map(|all| all.into_iter().find(|o| o.account == account)),
            Err(e) => return Some(no(fault(e).unwrap_or(401), e)),
        },
        (None, t) => {
            let login"""),
}
path, old, new = cases[sys.argv[1]]
s = open(path).read()
assert s.count(old) == 1, (path, s.count(old))
t = s.replace(old, new)
open(path, 'w').write(t)
