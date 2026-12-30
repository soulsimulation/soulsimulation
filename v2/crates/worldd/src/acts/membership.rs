//! #9221. A link may follow a role held when it is made. Save the public role link and
//! its leader's link in the very same change group. Neither the nearest activity nor a
//! new holder of the same role after a restart can take their place.
use super::{Acts, Json, entry_as_written};
use replica::effects::{Body, Change, ChangeRec, Effect, Rest};
use replica::encode::{Name, Value};
use replica::ids::Id;
use replica::tree::Tree;
use replica::world_model::{Audience, End};

/// The sole public link of this type, its role, and the lead role if different.
/// A tag alone after clearing. No entry using this rule may define its own field here.
pub(super) const F_WHILE_MEMBER: u64 = 165;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Membership {
    roles: Vec<String>,
    lead: String,
}

fn tag() -> Value {
    Value::Text(Name::new("souls:while-member").unwrap())
}

pub(super) fn public(def: &Json) -> bool {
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
        let fields = entry.get("state").and_then(Json::obj).unwrap_or_default();
        let occupied = fields.iter().any(|(_, f)| match f.get("n") {
            Some(Json::Int(n)) => u64::try_from(*n) == Ok(F_WHILE_MEMBER),
            _ => false,
        });
        let watched = entry
            .get("links")?
            .obj()?
            .iter()
            .filter(|(_, l)| l.get("while_member").is_some());
        if occupied || watched.count() != 1 {
            return None;
        }
        Some(Self {
            roles: rule
                .get("roles")?
                .arr()?
                .iter()
                .map(|r| r.str().map(str::to_owned))
                .collect::<Option<_>>()?,
            lead: rule.get("lead")?.str()?.to_owned(),
        })
    }

    // Only consider the activity's own public role links. The lead must be present
    // and unique. An unbound question remains unbound for its entire lifetime.
    fn held(&self, kinds: &Json, tree: &Tree, body: Id, link: Id) -> Option<Saved> {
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
            Some(Saved {
                link,
                body,
                activity: r.other,
                member: r.link,
                lead: (leader.link != r.link).then_some(leader.link),
                role: tree.ty(r).clone(),
                floor: tree.ty(leader).clone(),
            })
        }))
    }

    pub(super) fn ended(&self, kinds: &Json, tree: &Tree, node: Id, link: Id, body: Id) -> bool {
        let Some(owner) = tree.handle(node).and_then(|h| tree.node(h)) else {
            return false;
        };
        if owner.audience() != Audience::Everyone
            || !matches!(tree.link(link),Some((_,[who,target],End::Second,Audience::Everyone)) if who == body && target == node)
        {
            return false;
        }
        let Some(row) = owner.fields().get(&F_WHILE_MEMBER).and_then(Saved::read) else {
            return false;
        };
        if !row.matches(link, body) {
            return false;
        }
        if let Some(activity) = tree.handle(row.activity).and_then(|h| tree.node(h)) {
            if activity.audience() != Audience::Everyone {
                return false;
            }
            let Some(entry) = entry_as_written(kinds, tree, &activity) else {
                return false;
            };
            if !self
                .roles
                .iter()
                .any(|r| role(&entry, r).as_deref() == Some(row.role.as_str()))
                || role(&entry, &self.lead).as_deref() != Some(row.floor.as_str())
            {
                return false;
            }
        }
        // A surviving edge has to be the original public one. A mismatched
        // or hidden edge cannot establish that somebody left an activity.
        let valid = |id, ty: &Name, actor: Option<Id>| match tree.link(id) {
            None => Some(false),
            Some((t, [who, target], End::Second, Audience::Everyone))
                if target == row.activity && t == ty && actor.is_none_or(|b| b == who) =>
            {
                Some(true)
            }
            _ => None,
        };
        let member = valid(row.member, &row.role, Some(body));
        let lead = row
            .lead
            .map_or(Some(true), |id| valid(id, &row.floor, None));
        matches!(
            (member, lead),
            (Some(false), Some(_)) | (Some(_), Some(false))
        )
    }
}

/// Engine data. Store IDs in their ordinary representation, including scope.
/// A post may be newer than its activity, even across several restarts.
#[derive(Debug, PartialEq)]
struct Saved {
    link: Id,
    body: Id,
    activity: Id,
    member: Id,
    lead: Option<Id>,
    role: Name,
    floor: Name,
}

impl Saved {
    fn matches(&self, link: Id, body: Id) -> bool {
        self.link == link && self.body == body
    }

    fn value(self) -> Value {
        let mut ids = vec![
            tag(),
            self.link.to_value(),
            self.body.to_value(),
            self.activity.to_value(),
            Value::Text(self.role),
            Value::Text(self.floor),
            self.member.to_value(),
        ];
        ids.extend(self.lead.map(Id::to_value));
        Value::Array(ids)
    }

    fn read(value: &Value) -> Option<Self> {
        use replica::effects::read_id;
        let Value::Array(row) = value else {
            return None;
        };
        let [
            Value::Text(tag),
            link,
            body,
            activity,
            Value::Text(role),
            Value::Text(floor),
            member,
            rest @ ..,
        ] = row.as_slice()
        else {
            return None;
        };
        if tag.as_str() != "souls:while-member" {
            return None;
        }
        let member = read_id(member).ok()?;
        let lead = match rest {
            [] if role == floor => None,
            [other] if role != floor && read_id(other).ok()? != member => {
                Some(read_id(other).ok()?)
            }
            _ => return None,
        };
        Some(Self {
            link: read_id(link).ok()?,
            body: read_id(body).ok()?,
            activity: read_id(activity).ok()?,
            member,
            lead,
            role: role.clone(),
            floor: floor.clone(),
        })
    }
}

/// None means the field belongs to older content. Only touch a field that
/// is absent, carries our empty marker, or contains a complete record.
fn prior(value: Option<&Value>) -> Option<Option<Saved>> {
    match value {
        None => Some(None),
        Some(Value::Array(v)) if v.as_slice() == [tag()] => Some(None),
        Some(other) => Saved::read(other).map(Some),
    }
}

impl Acts {
    /// On a new link, sample membership once against the tree at commit. Clear its
    /// saved roles on every unlink, including the world's own expiry.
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
                let (ty, body, node, link, made) = match &c.change {
                    Change::Link {
                        link,
                        ty,
                        ends: [body, node],
                        owner: End::Second,
                        audience: Audience::Everyone,
                    } => (ty, *body, *node, *link, true),
                    Change::Unlink { link } => {
                        let Some((ty, [body, node], End::Second, Audience::Everyone)) =
                            tree.link(*link)
                        else {
                            continue;
                        };
                        (ty, body, node, *link, false)
                    }
                    _ => continue,
                };
                if e.envelope.node != node || e.envelope.audience != Audience::Everyone {
                    continue;
                }
                let Some((_, Some(rule))) = self
                    .about
                    .iter()
                    .find(|a| a.body == body && a.node == node && a.ty == ty.as_str())
                    .and_then(|a| a.current(&self.kinds, tree))
                else {
                    continue;
                };
                let Some(owner) = tree.handle(node).and_then(|h| tree.node(h)) else {
                    continue;
                };
                let old = owner.fields().get(&F_WHILE_MEMBER);
                // An unfamiliar value can be legacy entry state. Never replace it.
                let Some(saved) = prior(old) else { continue };
                let next = if made {
                    rule.held(&self.kinds, tree, body, link)
                } else {
                    None
                };
                if next.is_none() && !saved.is_some_and(|s| made || s.matches(link, body)) {
                    continue;
                }
                sets.push(ChangeRec {
                    change: Change::Set {
                        node,
                        field: F_WHILE_MEMBER,
                        to: next.map_or_else(|| Value::Array(vec![tag()]), Saved::value),
                        by: None,
                    },
                    rest: Rest::new(),
                });
            }
            changes.extend(sets);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use replica::ids::{COUNTER_LIMIT, Scope};
    use replica::rules::json::parse;

    #[test]
    fn i9221_distance_uses_the_current_public_declaration() {
        let id = |n| Id::new(Scope([3; 16]), n).unwrap();
        let watch = super::super::AboutLink {
            body: id(2),
            node: id(1),
            ty: "test:helper".into(),
            began: None,
            in_hand: false,
        };
        let tree = Tree::start(id(1), Name::new("test:sign").unwrap());
        let entry = r#"{"test:sign":{"kind":"test:sign","links":{"helper":{"from":"body","most":1,"within_mm":15000,"audience":{"rule":"everyone"}}}}}"#;
        let limits = |s: &str| watch.current(&parse(s).unwrap(), &tree);
        assert_eq!(limits(entry), Some((15_000_000, None)));
        assert_eq!(
            limits(&entry.replace("15000", "9007199254740991")),
            Some((9_007_199_254_740_991_000, None))
        );
        assert_eq!(limits(&entry.replace("15000", "9007199254740992")), None);
        assert_eq!(limits(&entry.replace("15000", "0")), None);
        assert_eq!(limits(&entry.replace("everyone", "owner")), None);
        let changed = entry.replace(
            r#""most":1"#,
            r#""most":1,"while_member":{"roles":["guest"],"lead":"host"}"#,
        );
        assert!(matches!(limits(&changed), Some((_, Some(_)))));
        let conflict = changed.replace(r#""links":"#, r#""state":{"legacy":{"n":165}},"links":"#);
        assert_eq!(limits(&conflict), Some((15_000_000, None)));
        let alias = super::super::AboutLink {
            ty: "test:owner".into(),
            ..watch
        };
        assert_eq!(
            alias.current(&parse(&entry.replace("helper", "owner")).unwrap(), &tree),
            None
        );
    }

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
        let member = id(2, 0);
        let lead = id(3, COUNTER_LIMIT - 1);
        let row = Saved {
            link: posted,
            body: id(1, 1),
            activity: id(2, 1),
            member,
            lead: Some(lead),
            role: Name::new("test:guest").unwrap(),
            floor: Name::new("test:host").unwrap(),
        }
        .value();
        let record = Saved::read(&row).unwrap();
        assert_eq!(record.member, member);
        assert_eq!(record.lead, Some(lead));
        assert!(!record.matches(id(2, 42), id(1, 1)));
        assert!(!record.matches(posted, id(2, 1)));
        assert!(Saved::read(&Value::Array(vec![lead.to_value()])).is_none());
        assert!(prior(Some(&Value::Uint(1))).is_none());
        assert!(prior(Some(&Value::Array(vec![]))).is_none());
        assert_eq!(prior(Some(&Value::Array(vec![tag()]))), Some(None));
        assert_eq!(prior(None), Some(None));
        assert_eq!(unique([member, lead].into_iter()), None);
    }
}
