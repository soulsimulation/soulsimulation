//! #11041: what the acts of a new definition make is held to what they make it of, where the act is defined: a `create`
//! that sets a field its thing's kind does not have, or a value the field does not take ([`replica::kinds::state::made`]),
//! would be refused each time a Soul did it. The definition is refused `kind.effects` instead, naming the act.

use replica::edit::{Edit, Op, Refused};
use replica::encode::Value;
use replica::kinds::defined::{self, defined_named};
use replica::kinds::state;
use replica::rules::json::Value as Json;
use replica::tree::Tree;
use replica::world_model::plain;

/// Refuses the first definition of `edit`, a checked one, with an act that makes a thing it never could. The kinds made
/// are the world's own, of the entries `boot`, those `tree` holds and those `edit` itself defines.
pub fn checked(edit: &Edit, boot: &Json, tree: &Tree) -> Result<(), Refused> {
    let new: Vec<_> = (edit.ops.iter().enumerate())
        .filter_map(|(i, op)| {
            let Op::Place { kind, fields, .. } = op else {
                return None;
            };
            let (Some(Value::Text(full)), Some(Value::Bytes(record))) =
                (fields.get(&defined::NAME), fields.get(&defined::ENTRY))
            else {
                return None;
            };
            if !defined::is_definition(kind.as_str()) {
                return None;
            }
            Some((i, defined::stored(full.as_str(), record)?))
        })
        .collect();
    for (i, d) in &new {
        for (form, f) in d.entry.get("forms").and_then(Json::obj).unwrap_or(&[]) {
            for e in f.get("effects").and_then(Json::arr).unwrap_or(&[]) {
                let (Some("create"), Some(kind), Some(set)) = (
                    e.get("change").and_then(Json::str),
                    e.get("kind").and_then(Json::str),
                    e.get("set").and_then(Json::arr),
                ) else {
                    continue;
                };
                let own = (new.iter().map(|(_, d)| d.clone()))
                    .find(|d| d.full == kind)
                    .or_else(|| defined_named(tree, kind));
                let Some(entry) = own
                    .as_ref()
                    .map(|d| &d.entry)
                    .or_else(|| boot.get(plain(kind)))
                else {
                    continue;
                };
                for x in set {
                    let (Some(field), Some(to)) = (x.get("field").and_then(Json::str), x.get("to"))
                    else {
                        continue;
                    };
                    if let Some(why) = state::made(entry, field, to) {
                        return Err(Refused {
                            op: Some(*i),
                            name: "kind.effects",
                            detail: format!("{form}: {why}"),
                        });
                    }
                }
            }
        }
    }
    Ok(())
}
