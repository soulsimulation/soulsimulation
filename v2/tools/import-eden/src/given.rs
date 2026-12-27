//! A world given by its nodes (#9623): the facts of a throwaway copy (`v2/tools/dev/run.sh --copy <export file>`)
//! carry, beside an empty world's ground, the nodes a creator's client wrote to a file (`god export`: `souls-world/1`)
//! as the facts' `nodes`, and the words they name as `names` (their SHA-256 to the text). They are committed as the
//! facts' own things are, each at the pose and with the fields the file gives, so the build that reads them judges them
//! by what every world's tree must hold, not by the rules for a creator's new edit (a world may hold two things that
//! stand through each other; an edit may not add one).
//!
//! - **Ids** are this world's own, minted in the file's order; a field that names a node or a link names the new one.
//!   One that names anything else is refused ([`Given::value`]): what writes the facts leaves such a field out. A
//!   refusal names a kind and a field, never an id or a value of the file: its reader may paste it anywhere.
//! - **Kinds.** The file names a kind by the revision of the build that wrote it. This build's kind of the same name is
//!   meant ([`Given::kind`]); a kind neither the facts nor an entry has gets a row of its own ([`Given::rows`]), so its
//!   things are what their fields say. A `souls:` kind this build does not know is refused.
//! - **The kinds its creator made** (#10891) are the file's `souls:kind` nodes: they are defined here too, each revision
//!   the things are of, before every thing ([`Given::own`]). So they are the creator's in this world as in that one, to
//!   change and to export again. Each is read as a served world reads the definitions it holds, and refused for a word
//!   this build doesn't know ([`defined::read_given`]). Where one names another kind by its revision, it names the one
//!   this world has.
//! - **The world and its ground** are the facts' own: the ground takes the file's fields, the world only its palette and
//!   where new Souls arrive ([`CARRIED`]); its clock, calendar and weather are its own.

use crate::json::Json;
use crate::{F_ORIGIN, FLOOR, GROUND, R, ROOM, WINDOW, hex, i, kind_name, name, need, s};
use replica::audience::REFERENCE;
use replica::effects::Change;
use replica::encode::{Value, to_hex};
use replica::ids::{Id, Scope, sha256};
use replica::kinds::defined;
use replica::pose::{Frame, Pose, Quat, Support, Vec3};
use replica::world_model::{Audience, End, plain};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// The world node's fields a file carries over: its sky's palette and where new Souls arrive.
const CARRIED: [u64; 2] = [89, 92];

/// A kind the file defines, as this world holds it.
struct Own<'a> {
    /// The full name the file has it under, and its node there.
    was: &'a str,
    node: &'a str,
    full: String,
    bytes: Vec<u8>,
}

pub(crate) struct Given<'a> {
    nodes: &'a [Json],
    /// The file's id of each node and link, to this world's.
    ids: BTreeMap<&'a str, Id>,
    root: &'a str,
    ground: &'a str,
}

/// Whether the facts give the world by its nodes. Every start of every world asks: the text is searched, and read only
/// when it holds the word at all.
pub fn given(facts: &str) -> R<bool> {
    if !facts.contains("\"nodes\"") {
        return Ok(false);
    }
    let facts = replica::rules::json::parse(facts).map_err(|e| format!("the facts: {e:?}"))?;
    Ok(facts.get("nodes").is_some())
}

/// The plain kinds that hold a floor, and the slots each plain kind's things are used by, as the file has them.
#[derive(Default)]
pub(crate) struct Holds {
    pub floors: BTreeSet<String>,
    pub slots: BTreeMap<String, BTreeSet<i64>>,
}

fn kind_of(n: &Json) -> R<&str> {
    Ok(plain(s(n, "kind")?))
}

/// Whether a node is the definition of a kind.
fn defines(n: &Json) -> bool {
    kind_of(n) == Ok(plain(&defined::kind().0))
}

/// Every kind `text` names by its revision (`name@1220` and 64 hex digits): where the name begins and ends. Two never
/// overlap: a name that stands right behind another begins where that one ends.
fn revisions(text: &str) -> Vec<(usize, usize)> {
    let b = text.as_bytes();
    let named = |c: &u8| c.is_ascii_alphanumeric() || b"_-.:/".contains(c);
    let mut last = 0;
    text.match_indices("@1220")
        .filter_map(|(at, _)| {
            let end = at + 5 + 64;
            let hex = b.get(at + 5..end)?;
            let before = b.get(last..at)?;
            let from = at - before.iter().rev().take_while(|c| named(c)).count();
            if !hex.iter().all(u8::is_ascii_hexdigit) || from == at {
                return None;
            }
            last = end;
            Some((from, end))
        })
        .collect()
}

impl<'a> Given<'a> {
    /// The nodes `f` gives, if any: one world, one open ground under it.
    pub fn of(f: &'a Json) -> R<Option<Given<'a>>> {
        let Some(nodes) = f.get("nodes").map(Json::arr) else {
            return Ok(None);
        };
        let one = |what: &str, is: &dyn Fn(&Json) -> bool| -> R<&'a str> {
            let mut found = nodes.iter().filter(|n| is(n));
            match (found.next(), found.next()) {
                (Some(n), None) => s(n, "id"),
                _ => Err(format!("the given nodes have not one {what}")),
            }
        };
        let root = one("world", &|n| {
            n.get("parent").is_none_or(|p| p.str().is_none())
        })?;
        let ground = one("open ground", &|n| {
            kind_of(n) == Ok(GROUND) && n.get("parent").and_then(Json::str) == Some(root)
        })?;
        Ok(Some(Given {
            nodes,
            ids: BTreeMap::new(),
            root,
            ground,
        }))
    }

    /// The nodes to make: all but the world and its ground.
    fn made(&self) -> impl Iterator<Item = &'a Json> + '_ {
        self.nodes
            .iter()
            .filter(|n| !matches!(s(n, "id"), Ok(id) if id == self.root || id == self.ground))
    }

    /// The kinds the file defines, as this world holds them, each after those it names. `pinned`: the kinds this build
    /// gives the world, by plain name.
    fn own(&self, pinned: &BTreeMap<&str, Vec<&str>>) -> R<Vec<Own<'a>>> {
        let mut left = Vec::new();
        for n in self.made().filter(|n| defines(n)) {
            let field = |k: u64| n.get("fields").and_then(|f| f.get(&k.to_string()));
            let was = (field(defined::NAME).and_then(Json::str))
                .ok_or("a kind its creator made has no name")?;
            let text = (field(defined::ENTRY).and_then(|v| v.get("hex")?.str()))
                .and_then(|h| String::from_utf8(hex(h).ok()?).ok())
                .ok_or_else(|| format!("the kind {} cannot be read", plain(was)))?;
            left.push((was, s(n, "id")?, text));
        }
        let mut out: Vec<Own> = Vec::new();
        while !left.is_empty() {
            let waits: BTreeSet<&str> = left.iter().map(|(was, ..)| *was).collect();
            let (now, later): (Vec<_>, Vec<_>) = (left.into_iter()).partition(|(.., text)| {
                (revisions(text).iter()).all(|&(a, b)| !waits.contains(&text[a..b]))
            });
            if now.is_empty() {
                return Err("some kinds its creator made name each other's revisions".into());
            }
            for (was, node, text) in now {
                let mut said = String::with_capacity(text.len());
                let mut from = 0;
                for (a, b) in revisions(&text) {
                    let old = &text[a..b];
                    let new = (out.iter().find(|o| o.was == old))
                        .map(|o| o.full.as_str())
                        .or_else(|| pinned.get(plain(old))?.first().copied());
                    said.push_str(&text[from..a]);
                    said.push_str(new.unwrap_or(old));
                    from = b;
                }
                said.push_str(&text[from..]);
                let d = defined::read_given(said.as_bytes(), &|_| false).map_err(
                    |(name, detail)| {
                        format!(
                            "this build cannot read the kind {}: {name}: {detail}",
                            plain(was)
                        )
                    },
                )?;
                // Two revisions that differed only in what they named may be one now.
                out.push(Own {
                    was,
                    node,
                    full: d.full,
                    bytes: d.bytes,
                });
            }
            left = later;
        }
        Ok(out)
    }

    /// What the kinds of these nodes must hold.
    pub fn holds(&self) -> R<Holds> {
        let mut out = Holds::default();
        let by: BTreeMap<&str, &str> = (self.nodes.iter())
            .map(|n| Ok((s(n, "id")?, kind_of(n)?)))
            .collect::<R<_>>()?;
        for n in self.made() {
            let parent = *by
                .get(s(n, "parent")?)
                .ok_or("a given node's parent is not in the file")?;
            if kind_of(n)? == FLOOR {
                out.floors.insert(parent.to_owned());
            }
            if let Some(slot) = n
                .get("pose")
                .and_then(|p| p.get("slot"))
                .and_then(Json::int)
            {
                out.slots.entry(parent.to_owned()).or_default().insert(slot);
            }
        }
        Ok(out)
    }

    /// A `kinds` row for each kind of these nodes that `rows`, the facts' own, have none of.
    pub fn rows(&self, rows: &[Json]) -> R<Vec<Json>> {
        let mut known: BTreeSet<String> = (rows.iter())
            .map(|k| Ok(kind_name(s(k, "name")?)))
            .collect::<R<_>>()?;
        known.extend([GROUND, FLOOR, ROOM, WINDOW, crate::PLACE].map(str::to_owned));
        // What the file defines is a kind of the world's tree, not one of its start.
        known.insert(plain(&defined::kind().0).to_owned());
        for n in self.made().filter(|n| defines(n)) {
            let name = n
                .get("fields")
                .and_then(|f| f.get(&defined::NAME.to_string())?.str());
            known.extend(name.map(|k| plain(k).to_owned()));
        }
        let mut out = Vec::new();
        for n in self.made() {
            let kind = kind_of(n)?;
            if known.contains(kind) {
                continue;
            }
            if kind.starts_with("souls:") {
                return Err(format!(
                    "this build has no kind {kind}, which the file uses"
                ));
            }
            known.insert(kind.to_owned());
            let hash = to_hex(&sha256(format!("souls/given/{kind}").as_bytes()));
            out.push(Json::Obj(
                [
                    ("ref", kind),
                    ("hash", hash.as_str()),
                    ("name", kind),
                    ("form", "point"),
                    ("layer", "solid"),
                ]
                .map(|(k, v)| (k.to_owned(), Json::Str(v.to_owned())))
                .into(),
            ));
        }
        Ok(out)
    }

    /// Gives every node and link its id in this world.
    pub fn mint(&mut self, root: Id, ground: Id, mut id: impl FnMut() -> R<Id>) -> R<()> {
        self.ids = BTreeMap::from([(self.root, root), (self.ground, ground)]);
        let made: Vec<&Json> = self.made().collect();
        for n in made {
            if self.ids.insert(s(n, "id")?, id()?).is_some() {
                return Err(format!(
                    "the file has two things of one id, the second a {}",
                    kind_of(n)?
                ));
            }
        }
        for l in self.links() {
            if self.ids.insert(s(l, "id")?, id()?).is_some() {
                return Err("the file has two links, or a link and a thing, of one id".into());
            }
        }
        Ok(())
    }

    fn links(&self) -> impl Iterator<Item = &'a Json> + use<'a> {
        let nodes = self.nodes;
        nodes
            .iter()
            .flat_map(|n| n.get("links").map(Json::arr).unwrap_or(&[]))
    }

    fn id(&self, of: &str) -> R<Id> {
        self.ids
            .get(of)
            .copied()
            .ok_or_else(|| "it names something that is not in the file".to_owned())
    }

    /// A value as the export writes it (`plainValue` in the client's `genesis.mjs`).
    fn value(&self, v: &Json) -> R<Value> {
        let one = |k: &str| v.get(k).and_then(Json::str);
        if let Some(h) = one("words") {
            let h = hex(h).ok().and_then(|h| <[u8; 32]>::try_from(h).ok());
            let h = h.ok_or("words by no hash")?;
            return Ok(Value::Map([(REFERENCE, reference(&h).to_value())].into()));
        }
        Ok(match v {
            Json::Int(n) => i(*n),
            Json::Str(t) => Value::Text(name(t).map_err(|_| "a name of no known form")?),
            Json::Arr(a) => Value::Array(a.iter().map(|x| self.value(x)).collect::<R<_>>()?),
            Json::Obj(_) => match (one("hex"), one("id"), one("int"), v.get("map")) {
                (Some(h), ..) => Value::Bytes(hex(h).map_err(|_| "bytes that are not hex digits")?),
                (_, Some(id), ..) => self.id(id)?.to_value(),
                (_, _, Some(n), _) => match (n.parse::<u64>(), n.parse::<i64>()) {
                    (Ok(u), _) => Value::Uint(u),
                    (_, Ok(n)) => i(n),
                    _ => return Err("a number that is not a whole one of 64 bits".into()),
                },
                (.., Some(m)) => Value::Map(
                    (m.arr().iter())
                        .map(|row| match row.arr() {
                            [Json::Int(k), v] if *k >= 0 => Ok((*k as u64, self.value(v)?)),
                            _ => Err("a map's row is not [number, value]".to_owned()),
                        })
                        .collect::<R<_>>()?,
                ),
                _ => return Err("a value of no known form".into()),
            },
            _ => return Err("a value of no known form".into()),
        })
    }

    fn fields_of(&self, n: &Json) -> R<BTreeMap<u64, Value>> {
        let Some(Json::Obj(fields)) = n.get("fields") else {
            return Ok(BTreeMap::new());
        };
        let of = |k: &str| format!("a {}, field {k:.12}", kind_of(n).unwrap_or("?"));
        fields
            .iter()
            .map(|(k, v)| {
                let number = k.parse().map_err(|_| format!("{}: no number", of(k)))?;
                let value = self.value(v).map_err(|e| format!("{}: {e}", of(k)))?;
                Ok((number, value))
            })
            .collect()
    }

    /// The ground's fields as the file has them; its origin stays the facts'.
    pub fn ground_fields(&self) -> R<BTreeMap<u64, Value>> {
        let n = self.nodes.iter().find(|n| s(n, "id") == Ok(self.ground));
        let mut fields = self.fields_of(n.ok_or("no ground")?)?;
        fields.remove(&F_ORIGIN);
        Ok(fields)
    }

    /// This build's full name of a node's kind among `pinned`: the file's own when it is one, else the one of that
    /// plain name. Two may share it (a place's `eden:window` and a thing's): a part of a building is always written
    /// alike, so a revision not found here is the thing's, and `parts` (a building's) comes last. A kind of `own` is the
    /// revision the file has the thing of, else one of that name.
    fn kind<'k>(
        n: &Json,
        pinned: &BTreeMap<&str, Vec<&'k str>>,
        parts: &[&str],
        own: &'k [Own],
    ) -> R<&'k str> {
        let full = s(n, "kind")?;
        let last = || own.iter().rfind(|o| plain(o.was) == plain(full));
        if let Some(o) = own.iter().find(|o| o.was == full).or_else(last) {
            return Ok(&o.full);
        }
        let some = pinned.get(plain(full)).map_or(&[][..], Vec::as_slice);
        let own = some.iter().find(|k| **k == full);
        let thing = || some.iter().find(|k| !parts.contains(k));
        own.or_else(thing).or(some.first()).copied().ok_or_else(|| {
            let kind = plain(full);
            format!("this build has no kind {kind}, which the file uses")
        })
    }

    /// The changes that make these nodes, each with the node it is told of, in the order they can be made: what holds
    /// a thing and what it stands on before it, then every link, then the world's own fields.
    pub fn changes(&self, kinds: &[&str], parts: &[&str]) -> R<Vec<(Id, Change)>> {
        let mut pinned: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for k in kinds {
            pinned.entry(plain(k)).or_default().push(k);
        }
        let own = self.own(&pinned)?;
        let mut out = Vec::new();
        let mut defined_as = BTreeSet::new();
        for o in &own {
            if !defined_as.insert(o.full.as_str()) {
                continue;
            }
            let create = Change::Create {
                node: self.id(o.node)?,
                kind: name(&defined::kind().0)?,
                pose: Pose {
                    frame: Frame {
                        node: self.id(self.root)?,
                        slot: None,
                    },
                    position: Vec3::new(0, 0, 0),
                    orientation: Quat::IDENTITY,
                    support: Support::None,
                },
                audience: Audience::Everyone,
                fields: BTreeMap::from([
                    (defined::NAME, Value::Text(name(&o.full)?)),
                    (defined::ENTRY, Value::Bytes(o.bytes.clone())),
                ]),
            };
            out.push((self.id(self.root)?, create));
        }
        // A thing waits for what it is in, then for what it stands on.
        let mut there = BTreeSet::from([self.root, self.ground]);
        let mut waiting: BTreeMap<&str, Vec<&Json>> = BTreeMap::new();
        let mut ready: VecDeque<&Json> = self.made().filter(|n| !defines(n)).collect();
        let mut left = ready.len();
        while let Some(n) = ready.pop_front() {
            let parent = s(n, "parent")?;
            let on = (n.get("pose"))
                .and_then(|p| p.get("support")?.get("node")?.str())
                .unwrap_or(parent);
            if let Some(first) = [parent, on].into_iter().find(|x| !there.contains(x)) {
                waiting.entry(first).or_default().push(n);
                continue;
            }
            let id = s(n, "id")?;
            let create = Change::Create {
                node: self.id(id)?,
                kind: name(Self::kind(n, &pinned, parts, &own)?)?,
                pose: self
                    .pose(n)
                    .map_err(|e| format!("where a {} stands: {e}", kind_of(n).unwrap_or("?")))?,
                audience: Audience::Everyone,
                fields: self.fields_of(n)?,
            };
            out.push((self.id(parent)?, create));
            there.insert(id);
            left -= 1;
            ready.extend(waiting.remove(id).unwrap_or_default());
        }
        if let Some(first) = waiting.values().flatten().next() {
            return Err(format!(
                "{left} of the file's things stand on or in something that is not in it, one of them a {}",
                kind_of(first)?
            ));
        }
        for l in self.links() {
            let ends = match need(l, "ends")?.arr() {
                [Json::Str(a), Json::Str(b)] => [self.id(a)?, self.id(b)?],
                _ => return Err("a given link has not two ends".into()),
            };
            let (owner, of) = match l.get("owner").and_then(Json::int) {
                Some(1) => (End::Second, ends[1]),
                _ => (End::First, ends[0]),
            };
            let link = Change::Link {
                link: self.id(s(l, "id")?)?,
                ty: name(s(l, "type")?)?,
                ends,
                owner,
                audience: Audience::Everyone,
            };
            out.push((of, link));
        }
        let world = self.nodes.iter().find(|n| s(n, "id") == Ok(self.root));
        for (field, to) in self.fields_of(world.ok_or("no world")?)? {
            if CARRIED.contains(&field) {
                let node = self.id(self.root)?;
                out.push((
                    node,
                    Change::Set {
                        node,
                        field,
                        to,
                        by: None,
                    },
                ));
            }
        }
        Ok(out)
    }

    fn pose(&self, n: &Json) -> R<Pose> {
        let parent = self.id(s(n, "parent")?)?;
        let Some(p) = n.get("pose") else {
            return Ok(Pose {
                frame: Frame {
                    node: parent,
                    slot: None,
                },
                position: Vec3::new(0, 0, 0),
                orientation: Quat::from_yaw_mdeg(0).map_err(|e| format!("{e:?}"))?,
                support: Support::Surface {
                    surface: parent,
                    height: 0,
                },
            });
        };
        let whole = |v: &Json| {
            v.int()
                .or_else(|| v.str()?.parse().ok())
                .ok_or_else(|| "a pose of whole numbers".to_owned())
        };
        let list = |k: &str| need(p, k)?.arr().iter().map(whole).collect::<R<Vec<i64>>>();
        let (at, turn) = (list("at")?, list("orientation")?);
        let (&[x, y, z], &[w, a, b, c]) = (&at[..], &turn[..]) else {
            return Err("a pose is three and four numbers".into());
        };
        let sup = need(p, "support")?;
        let on = |k: &str| self.id(s(sup, k)?);
        Ok(Pose {
            frame: Frame {
                node: parent,
                slot: match p.get("slot") {
                    Some(k) => Some(u64::try_from(whole(k)?).map_err(|_| "a slot's number")?),
                    None => None,
                },
            },
            position: Vec3::new(x, y, z),
            orientation: Quat::new(w, a, b, c).map_err(|e| format!("{e:?}"))?,
            support: match sup.get("which").and_then(Json::int) {
                Some(0) => Support::None,
                Some(1) => Support::Surface {
                    surface: on("node")?,
                    height: sup.get("height").map(whole).transpose()?.unwrap_or(0),
                },
                Some(2) => Support::Slot,
                Some(3) => Support::Volume {
                    volume: on("node")?,
                },
                Some(4) => Support::Track,
                _ => return Err("a support this build does not know".into()),
            },
        })
    }
}

/// The reference the words of hash `h` go by in this world (#11111). What a creator wrote about a thing (its other names,
/// what it is, what it is for) is a reference in a world, and readers know such words by no other; only a title is known
/// by its hash. Made from the hash, so every start gives the same one, and nothing beside [`names`] has to be kept.
fn reference(h: &[u8; 32]) -> Id {
    let (mut scope, mut counter) = ([0; 16], [0; 8]);
    scope.copy_from_slice(&h[..16]);
    counter.copy_from_slice(&h[16..24]);
    let counter = u64::from_be_bytes(counter) >> 11;
    Id::new(Scope(scope), counter).expect("53 bits")
}

/// The words of `names` that `r` refers to, if a file gave them.
pub fn words_of(names: &BTreeMap<[u8; 32], String>, r: Id) -> Option<&str> {
    let mut from = [0; 32];
    from[..16].copy_from_slice(&r.scope().0);
    names
        .range(from..)
        .take_while(|(h, _)| h[..16] == from[..16])
        .find(|(h, _)| reference(h) == r)
        .map(|(_, text)| text.as_str())
}

/// The words the nodes name, by their SHA-256; one that is not the hash of its words is refused.
pub(crate) fn names(f: &Json) -> R<BTreeMap<[u8; 32], String>> {
    let Some(Json::Obj(names)) = f.get("names") else {
        return Ok(BTreeMap::new());
    };
    names
        .iter()
        .map(|(h, t)| {
            let text = t.str().ok_or("a name is not text")?;
            let hash = sha256(text.as_bytes());
            match to_hex(&hash) == *h {
                true => Ok((hash, text.to_owned())),
                false => Err("some of its words are not the ones their hash names".to_owned()),
            }
        })
        .collect()
}
