//! #9221. A link may follow a role held when it is made. Save the public role link and
//! its leader's link in the very same change group. Neither the nearest activity nor a
//! new holder of the same role after a restart can take their place.
use super::{Acts, Json, entry_as_written};
use replica::effects::{Body, Change, ChangeRec, Effect, Rest};
use replica::encode::Value;
use replica::ids::{COUNTER_LIMIT, Id};
use replica::tree::Tree;
use replica::world_model::{Audience, End};

#[derive(Clone, Debug)]
pub(super) struct Membership {
    roles: Vec<String>,
    lead: String,
    fields: [u64; 2],
}

fn public(def: &Json) -> bool {
    def.get("audience")
        .and_then(|v| v.get("rule"))
        .and_then(Json::str)
        == Some("everyone")
}

/// Reading a private role would disclose its presence through the public link.
fn role(entry: &Json, name: &str) -> Option<String> {
    entry.get("roles")?.get(name)?;
    let def = entry.get("links")?.get(name)?;
    if !public(def) || def.get("from")?.str()? != "body" {
        return None;
    }
    Some(replica::audience::link_type(
        entry.get("kind")?.str()?,
        name,
    ))
}

fn unique<T>(mut ids: impl Iterator<Item = T>) -> Option<T> {
    let first = ids.next()?;
    ids.next().is_none().then_some(first)
}

fn public_owner(tree: &Tree, link: Id, owner: Id) -> bool {
    matches!(tree.link(link), Some((_, [_, node], End::Second, Audience::Everyone)) if node == owner)
}

impl Membership {
    pub(super) fn read(entry: &Json, link: &str) -> Option<Self> {
        let def = entry.get("links")?.get(link)?;
        let rule = def.get("while_member")?;
        if !public(def)
            || def.get("from")?.str()? != "body"
            || !matches!(def.get("most")?, Json::Int(1))
        {
            return None;
        }
        let field = |key| {
            let f = entry.get("state")?.get(rule.get(key)?.str()?)?;
            if !public(f)
                || f.get("type")?.str()? != "int"
                || f.get("unit")?.str()? != "count"
                || !matches!(f.get("default")?, Json::Int(-1))
                || !matches!(f.get("min")?, Json::Int(-1))
                || !matches!(f.get("max")?, Json::Int(n) if u64::try_from(*n) == Ok(COUNTER_LIMIT - 1))
            {
                return None;
            }
            let Json::Int(n) = f.get("n")? else {
                return None;
            };
            u64::try_from(*n).ok()
        };
        let fields = [field("member_field")?, field("lead_field")?];
        (fields[0] != fields[1]).then_some(Self {
            roles: rule
                .get("roles")?
                .arr()?
                .iter()
                .map(|r| r.str().map(str::to_owned))
                .collect::<Option<_>>()?,
            lead: rule.get("lead")?.str()?.to_owned(),
            fields,
        })
    }

    // Only consider the activity's own public role links. The lead must be present
    // and unique. An unbound question remains unbound for its entire lifetime.
    fn held(&self, kinds: &Json, tree: &Tree, body: Id, link: Id) -> [Option<Id>; 2] {
        unique(tree.links_at(body).iter().filter_map(|r| {
            if r.audience != Audience::Everyone || !public_owner(tree, r.link, r.other) {
                return None;
            }
            let node = tree.node(tree.handle(r.other)?)?;
            if node.audience() != Audience::Everyone {
                return None;
            }
            let entry = entry_as_written(kinds, tree, &node)?;
            if entry.get("roles")?.get("now")?.get("floor")?.str()? != self.lead
                || !self
                    .roles
                    .iter()
                    .any(|name| role(&entry, name).as_deref() == Some(tree.ty(r).as_str()))
            {
                return None;
            }
            let lead = role(&entry, &self.lead)?;
            let leader = unique(tree.links_at(r.other).iter().filter(|l| {
                l.audience == Audience::Everyone
                    && tree.ty(l).as_str() == lead
                    && public_owner(tree, l.link, r.other)
            }))?;
            Some((r.link, leader.link))
        }))
        .map(|(member, lead)| counters(link, member, lead))
        .unwrap_or_default()
    }

    pub(super) fn ended(&self, tree: &Tree, node: Id, link: Id, body: Id) -> bool {
        let Some(owner) = tree.handle(node).and_then(|h| tree.node(h)) else {
            return false;
        };
        let [member, lead] = self.fields.map(|field| {
            let Value::Uint(n) = owner.fields().get(&field)? else {
                return None;
            };
            Id::new(link.scope(), *n)
        });
        let Some(member) = member else { return false };
        let Some((_, [who, activity], End::Second, Audience::Everyone)) = tree.link(member) else {
            return true;
        };
        who != body || lead.is_some_and(|leader| !public_owner(tree, leader, activity))
    }
}

/// The watched link provides the scope. Even a fork with reused counter values
/// cannot bind a link from a different scope. The leader may be the member.
fn counters(link: Id, member: Id, lead: Id) -> [Option<Id>; 2] {
    if member.scope() != link.scope() || lead.scope() != link.scope() {
        return [None, None];
    }
    [Some(member), (lead != member).then_some(lead)]
}

impl Acts {
    /// On a new link, sample membership once against the tree at commit. Clear its
    /// counters on every unlink, including the world's own expiry.
    pub(crate) fn record_membership(&self, tree: &Tree, effects: &mut [Effect]) {
        if self.about.is_empty() {
            return;
        }
        for e in effects {
            let Body::Changes(changes) = &mut e.body else {
                continue;
            };
            let mut sets = Vec::new();
            for c in changes.iter() {
                let (ty, body, node, made) = match &c.change {
                    Change::Link {
                        link,
                        ty,
                        ends: [body, node],
                        owner: End::Second,
                        audience: Audience::Everyone,
                    } => (ty, *body, *node, Some(*link)),
                    Change::Unlink { link } => {
                        let Some((ty, [body, node], End::Second, Audience::Everyone)) =
                            tree.link(*link)
                        else {
                            continue;
                        };
                        (ty, body, node, None)
                    }
                    _ => continue,
                };
                if e.envelope.node != node || e.envelope.audience != Audience::Everyone {
                    continue;
                }
                let Some(rule) = self
                    .about
                    .iter()
                    .find(|a| a.body == body && a.node == node && a.ty == ty.as_str())
                    .and_then(|a| a.membership.as_ref())
                else {
                    continue;
                };
                let ids = made
                    .map(|id| rule.held(&self.kinds, tree, body, id))
                    .unwrap_or_default();
                for (field, id) in rule.fields.into_iter().zip(ids) {
                    sets.push(ChangeRec {
                        change: Change::Set {
                            node,
                            field,
                            // Counters occupy the full unsigned 53-bit range. -1 means absent.
                            to: id.map_or(Value::Nint(0), |id| Value::Uint(id.counter())),
                            by: None,
                        },
                        rest: Rest::new(),
                    });
                }
            }
            changes.extend(sets);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use replica::ids::Scope;
    use replica::rules::json::parse;

    #[test]
    fn i9221_public_roles_only_and_no_implicit_choice_or_counter_alias() {
        let lecture = include_str!("../../../../../content/kinds/hall/screen_lecture.json");
        let original = parse(lecture).unwrap();
        for name in ["listener", "speaker"] {
            assert!(role(&original, name).is_some());
            let hidden = parse(&lecture.replace("everyone", "owner")).unwrap();
            assert_eq!(role(&hidden, name), None);
        }
        let id = |s, n| Id::new(Scope([s; 16]), n).unwrap();
        let posted = id(1, 42);
        let member = id(1, 0);
        let lead = id(1, COUNTER_LIMIT - 1);
        assert_eq!(counters(posted, member, lead), [Some(member), Some(lead)]);
        assert_eq!(counters(posted, lead, lead), [Some(lead), None]);
        assert_eq!(counters(posted, id(2, 0), lead), [None, None]);
        assert_eq!(
            counters(posted, member, id(2, COUNTER_LIMIT - 1)),
            [None, None]
        );
        assert_eq!(unique([member, lead].into_iter()), None);
    }
}
