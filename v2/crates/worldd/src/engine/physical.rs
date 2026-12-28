//! Physical entries shared by the live engine, edit checker and restart.
use super::*;
use replica::edit::Refused;

/// One physical reading of the boot entries and the creator's canonical definitions.
/// The entry readers use plain names. Admission still uses each exact full kind.
#[derive(Clone)]
pub struct Physical {
    pub entries: Arc<Json>,
    pub structure: Arc<sim::structure::Structure>,
    // All defined names, including dormant plans. True if their revisions agree.
    defined: BTreeMap<String, bool>,
}

/// What a creator does about a plan that names a part nobody has defined yet.
const PARTS_FIRST: &str =
    ": define the parts first, then the plan (or all of them in one batch, the plan last)";
/// What makes a thing a part that a crew carries.
const A_LOAD: &str = "a part has geometry.bounds_mm, two points of the role grip near its ends and an int \
                      state.carry_crew of 2 or more";

/// Where the two stand who carry a part that joins standing ones, when its entry does not say (`crew`): beside it, in
/// from its ends, on either side of its line. Beyond its ends stand the parts it goes between, and those who hold them.
/// By a short part no nearer to each other than both have room on one side of it. None for a part too wide to be held
/// from there, or too wide for how short it is, and for one more than two carry (#11640).
fn beside(part: &Json) -> Option<Json> {
    use sim::activity::carry::{GRIP_REACH, Load};
    let load = Load::of(part).ok().filter(|l| l.crew == 2)?;
    let off = (load.held_half().ok()?.z + OFF_ITS_SIDE).max(OFF_ITS_LINE);
    // A walk may end a little beyond the point it was sent to, and the hold is to be in reach from there too.
    let reach = GRIP_REACH - skills::route::AT_SPOT - TO_SPARE;
    let inward = (reach.pow(2) - off.pow(2)).checked_isqrt()?;
    let at = |along: i64| {
        let mm = |on: i64, middle: i64| {
            Json::Int(i128::from(if on == 0 { 0 } else { along + middle } / 1000))
        };
        let (on, middle) = (load.long, load.middle);
        Json::Arr(vec![mm(on.x, 0), mm(on.y, middle.y), mm(on.z, 0)])
    };
    let back = (load.grips[0] + inward).min(-OFF_ITS_MIDDLE);
    let front = (load.grips[1] - inward).max(OFF_ITS_MIDDLE);
    let along = (back - load.grips[0])
        .abs()
        .max((front - load.grips[1]).abs());
    if along > inward {
        return None;
    }
    let places = vec![at(back), at(front)];
    Some(Json::Obj(vec![
        ("carry_mm".into(), Json::Arr(places)),
        ("put_off_mm".into(), Json::Int(i128::from(off / 1000))),
    ]))
}

/// How far beside a part its carriers stand, µm: so far off its side that a standard body is clear of it even where its
/// walk ended a little short, and at least so far off its line, as the library's own beams and rails have it.
const OFF_ITS_SIDE: i64 =
    replica::kinds::sizes::Size::Standard.radius_mm() * 1000 + skills::route::AT_SPOT + TO_SPARE;
/// What the library's own rail leaves its carriers beyond that, about.
const TO_SPARE: i64 = 20_000;
const OFF_ITS_LINE: i64 = 450_000;
/// And how far from its middle along it at least: half the room of two bodies, and a walk's end.
const OFF_ITS_MIDDLE: i64 =
    replica::kinds::sizes::Size::Standard.radius_mm() * 1000 + skills::route::AT_SPOT;

impl Physical {
    /// Writer and map projection need exactly the same names at startup.
    pub fn install(&self, tree: &Tree, rules: &mut Rules) -> R<()> {
        self.consistent().map_err(|e| refusal(e.name, e.detail))?;
        for (name, kind) in replica::kinds::defined::kinds_in(tree) {
            if self.entries.get(plain(&name)).is_some() {
                rules.kinds.entry(name).or_insert(kind);
            }
        }
        Ok(())
    }

    pub fn current(boot: &Arc<Json>, tree: &Tree) -> Self {
        Self::read(boot, crate::activity_kinds::revisions(tree))
    }

    /// Whether both read the same entries of the same definitions.
    pub(crate) fn reads(&self, other: &Self) -> bool {
        self.defined == other.defined && self.entries.to_json() == other.entries.to_json()
    }

    fn read(boot: &Arc<Json>, mut records: Vec<(String, Json)>) -> Self {
        // Read all typed slots to discover implicit plans. An ordinary holder's
        // geometry must still be looked up by its exact revision.
        records.retain(|(k, _)| boot.get(k).is_none());
        let mut all = boot.obj().unwrap_or_default().to_vec();
        all.extend(records.iter().cloned().collect::<BTreeMap<_, _>>());
        let mut entries = Json::Obj(all);
        let structure = Arc::new(sim::structure::Structure::from_entries(&entries));
        let mut defined = BTreeMap::new();
        let mut physical = BTreeSet::new();
        for (k, e) in records {
            let current = entries.get(&k).unwrap();
            *defined.entry(k.clone()).or_insert(true) &= Self::compatible(&e, current);
            if Self::physical(&e, &structure) {
                physical.insert(k);
            }
        }
        if let Json::Obj(rows) = &mut entries {
            rows.retain(|(k, _)| {
                !defined.contains_key(k) || physical.contains(k) || structure.is_assembly(k)
            });
            // Only the engine's own reading says it: `crew` is in no kind's name, and the definition stays as written.
            for (_, e) in rows.iter_mut().filter(|(k, _)| structure.bears(k)) {
                if let Json::Obj(said) = e
                    && !said.iter().any(|(k, _)| k == "crew")
                    && let Some(crew) = beside(&Json::Obj(said.clone()))
                {
                    said.push(("crew".into(), crew));
                }
            }
        }
        Self {
            structure,
            entries: Arc::new(entries),
            defined,
        }
    }

    fn admits(place: &Json) -> impl Iterator<Item = &str> {
        let kinds = place.get("kinds");
        let one = place.get("admits").filter(|_| kinds.is_none());
        kinds
            .and_then(Json::arr)
            .unwrap_or_default()
            .iter()
            .chain(one)
            .filter_map(Json::str)
    }

    fn physical(e: &Json, structure: &sim::structure::Structure) -> bool {
        let rows = |key| e.get(key).and_then(Json::obj).unwrap_or_default();
        let has = |k, field| e.get(k).and_then(|v| v.get(field)).is_some();
        let admits = || rows("slots").iter().flat_map(|(_, s)| Self::admits(s));
        sim::activity::carry::states_load(e)
            || (admits().any(|k| structure.stands(k)) && admits().any(|k| structure.bears(k)))
            || has("geometry", "held_mm")
            || has("state", "raise_crew")
            || rows("points")
                .iter()
                .any(|(_, p)| p.get("role").and_then(Json::str) == Some("joint"))
            || rows("slots").iter().any(|(_, s)| s.get("joins").is_some())
    }

    /// Changes to labels, cards, role programs and unrelated fields need no new physical reading.
    fn compatible(a: &Json, b: &Json) -> bool {
        let links = |e: &Json| {
            let rows = e.get("links").and_then(Json::obj).unwrap_or_default();
            rows.iter()
                .filter(|(_, v)| {
                    v.get("from")
                        .and_then(Json::str)
                        .is_some_and(|s| s.contains(':'))
                })
                .cloned()
                .collect::<Vec<_>>()
        };
        let state = |e: &Json, k: &str| e.get("state").and_then(|s| s.get(k)).cloned();
        // Where a load's crew stands (`crew`, #9006) is beside the meaning and in no kind's hash: a creator's
        // revision of it alone keeps the kind's name and is no new physical reading (a world holding one starts).
        ["geometry", "points", "slots", "children", "motion"]
            .iter()
            .all(|k| a.get(k) == b.get(k))
            && links(a) == links(b)
            && [
                "hold_crew",
                "carry_crew",
                "raise_crew",
                "brace_levels",
                "symmetry",
                "member_steps",
                "member_raise_foot_mm",
            ]
            .iter()
            .all(|k| state(a, k) == state(b, k))
    }

    /// Every declared join has a destination and a readable pair. Point names are optional.
    fn validate(&self, name: &str, e: &Json) -> Result<(), String> {
        let one = Json::Obj(vec![(name.to_owned(), e.clone())]);
        if let Some(r) = Stated::read(&one).unread.get(name) {
            return Err(r.detail.clone());
        }
        let slots = e.get("slots");
        for (key, slot) in slots.and_then(Json::obj).unwrap_or_default() {
            let Some(joins) = slot.get("joins") else {
                continue;
            };
            let path = format!("{name}.slots.{key}.joins");
            for (i, j) in joins
                .arr()
                .ok_or_else(|| format!("{path} must be a list"))?
                .iter()
                .enumerate()
            {
                let at = format!("{path}[{i}]");
                let to = j
                    .get("to")
                    .and_then(Json::str)
                    .filter(|t| *t != key)
                    .ok_or_else(|| format!("{at}.to names another place"))?;
                let dest = slots
                    .and_then(|s| s.get(to))
                    .ok_or_else(|| format!("{at}.to unknown place {to}"))?;
                let connectors = |place: &Json, which: &str| {
                    let mut points = Vec::new();
                    for k in Self::admits(place) {
                        for (p, c) in self
                            .entries
                            .get(k)
                            .and_then(|e| e.get("points"))
                            .and_then(Json::obj)
                            .unwrap_or_default()
                        {
                            if j.get(which).is_none_or(|n| n.str() == Some(p))
                                && c.get("role").and_then(Json::str) == Some("joint")
                                && let (Some(conn), Some(mates)) = (
                                    c.get("connector").and_then(Json::str),
                                    c.get("mates").and_then(Json::str),
                                )
                            {
                                points.push((k.to_owned(), conn, mates));
                            }
                        }
                    }
                    points
                };
                let (a, b) = (connectors(slot, "own"), connectors(dest, "its"));
                if !self.structure.is_assembly(name)
                    || !a.iter().any(|(x, c, m)| {
                        b.iter().any(|(y, d, n)| {
                            c == n && d == m && self.structure.joint_type(x, y).is_some()
                        })
                    })
                {
                    let unknown = |place| Self::admits(place).find(|k| self.unknown(k));
                    return Err(match unknown(slot).or_else(|| unknown(dest)) {
                        Some(k) => {
                            format!("{at} joins {k}, which is not defined here{PARTS_FIRST}")
                        }
                        None => format!("{at} has no admitted pair of joining kinds"),
                    });
                }
            }
        }
        self.buildable(name, e)
    }

    /// Whether `k` names a kind and none of that name is known here.
    fn unknown(&self, k: &str) -> bool {
        k.contains(':') && self.entries.get(k).is_none() && !self.defined.contains_key(k)
    }

    /// A plan its Souls build together (a child of it is an activity whose members the world gives their work on an
    /// assembly) takes only parts that such a crew can carry, and hold while they stand. The build would stop for good at
    /// the first other one, and nobody in it could clear that (#11640).
    fn buildable(&self, name: &str, e: &Json) -> Result<(), String> {
        fn children(e: &Json) -> impl Iterator<Item = &str> {
            let rows = e.get("children").and_then(Json::obj).unwrap_or_default();
            rows.iter().filter_map(|(_, c)| c.get("kind")?.str())
        }
        let worked = steps::worked_kinds(&self.entries);
        let Some(crew) = children(e).find(|k| worked.contains(plain(k))) else {
            return Ok(());
        };
        // Those who hold a part are of the crew that this activity forms: a take-apart's are a carry's.
        let crew = steps::formed_crew(&self.entries, crew);
        let slots = e.get("slots").and_then(Json::obj).unwrap_or_default();
        // One that states no joins may be there before its parts, and waits for them.
        let joins = slots.iter().any(|(_, slot)| slot.get("joins").is_some());
        for (key, slot) in slots {
            let will_do = |k: &str| -> Result<(), String> {
                let at = format!("{name}.slots.{key} takes {k}, ");
                if joins && self.unknown(k) {
                    return Err(format!("{at}which is not defined here{PARTS_FIRST}"));
                }
                // What joins nothing is no part of the assembly: a creator puts it in its place.
                let Some(part) = self.entries.get(k).filter(|_| self.structure.is_part(k)) else {
                    return Ok(());
                };
                let load = sim::activity::carry::Load::of(part)
                    .map_err(|w| format!("{at}which no crew can carry ({w}): {A_LOAD}"))?;
                if load.crew < 2 {
                    return Err(format!(
                        "{at}whose state.carry_crew (else its hold_crew) is {}: a build carries every part with two or \
                         more; say how many in {k}'s state.carry_crew",
                        load.crew
                    ));
                }
                if self.structure.stands(k) && !children(part).any(|c| plain(c) == plain(crew)) {
                    return Err(format!(
                        "{at}which stands and is held by its crew, but {k}'s children admit none: add \
                         \"children\": {{\"crew\": {{\"kind\": \"{crew}\", \"most\": 2}}}} to {k}"
                    ));
                }
                if let Some(far) = steps::carries_out_of_reach(&load, part) {
                    return Err(format!(
                        "{at}and {k}'s crew.carry_mm and crew.put_off_mm stand a carrier {} mm from the grip at its \
                         end: at most {} mm",
                        far / 1000,
                        sim::activity::carry::GRIP_REACH / 1000
                    ));
                }
                Ok(())
            };
            // Of several kinds that a place takes, one that will do fills it.
            let mut kinds = Self::admits(slot).filter(|k| k.contains(':')).map(will_do);
            if let Some(Err(why)) = kinds.next()
                && !kinds.any(|k| k.is_ok())
            {
                return Err(why);
            }
        }
        Ok(())
    }

    fn consistent(&self) -> Result<(), Refused> {
        for (name, same) in &self.defined {
            if !same && self.entries.get(name).is_some() {
                return Err(Refused {
                    op: None,
                    name: "kind.invalid",
                    detail: format!("{name} has incompatible physical revisions"),
                });
            }
        }
        Ok(())
    }

    pub(crate) fn preserves(&self, old: &sim::structure::Structure) -> Result<(), Refused> {
        self.consistent()?;
        for name in old.kinds().0 {
            if (self.defined.contains_key(name) || self.entries.get(name).is_some())
                && !self.structure.preserves(old, name)
            {
                return Err(Refused {
                    op: None,
                    name: "kind.in-use",
                    detail: format!("a definition changes supports of {name}"),
                });
            }
        }
        Ok(())
    }

    /// Compile the prospective catalogue before placement geometry, including earlier definitions
    /// in this batch. Normal edit admission still checks their namespaces, hashes and ordering.
    pub(crate) fn after(
        &self,
        boot: &Arc<Json>,
        tree: &Tree,
        ops: &[replica::edit::Op],
    ) -> Result<Option<Self>, Refused> {
        use replica::{
            edit::{Op, Ref},
            kinds::defined,
        };
        let mut added = Vec::new();
        let mut removed = BTreeSet::new();
        for (i, op) in ops.iter().enumerate() {
            match op {
                Op::Place { kind, fields, .. } if defined::is_definition(kind.as_str()) => {
                    if let Some(Value::Bytes(b)) = fields.get(&defined::ENTRY)
                        && let Ok(d) = defined::read_new(b, &|_| false)
                    {
                        added.push((i, d));
                    }
                }
                Op::Remove {
                    node: Ref::New(name),
                } => {
                    added.retain(|(n, _)| !matches!(&ops[*n],Op::Place{name:k,..} if k==name));
                }
                Op::Remove {
                    node: Ref::Node(id),
                } if tree
                    .handle(*id)
                    .and_then(|h| tree.node(h))
                    .is_some_and(|n| defined::is_definition(n.kind().as_str())) =>
                {
                    removed.insert(*id);
                }
                _ => {}
            }
        }
        if added.is_empty() && removed.is_empty() {
            return Ok(None);
        }
        // Mirror the root's revision order. Keep the prior reading for comparisons
        // even when the same batch withdraws a definition before replacing it.
        let mut records = Vec::new();
        for (id, full, bytes) in defined::nodes(tree) {
            if !removed.contains(&id)
                && let Some(d) = defined::stored(&full, &bytes)
            {
                let k = plain(&full);
                records.push((k.to_owned(), d.entry.clone()));
            }
        }
        let mut revisions: BTreeMap<_, _> = crate::activity_kinds::definitions(tree)
            .into_iter()
            .collect();
        records.extend(
            added
                .iter()
                .map(|(_, d)| (plain(&d.full).to_owned(), d.entry.clone())),
        );
        let next = Self::read(boot, records);
        for (i, d) in &added {
            let k = plain(&d.full);
            if let Some(old) = revisions.insert(k.to_owned(), d.entry.clone())
                && (Self::physical(&old, &self.structure)
                    || Self::physical(&d.entry, &next.structure))
                && !Self::compatible(&old, &d.entry)
            {
                return Err(Refused {
                    op: Some(*i),
                    name: "kind.invalid",
                    detail: format!(
                        "operation {i}: {k} has another physical revision, use a distinct name"
                    ),
                });
            }
            next.validate(plain(&d.full), &d.entry)
                .map_err(|detail| Refused {
                    op: Some(*i),
                    name: "kind.invalid",
                    detail: format!("operation {i}: {detail}"),
                })?;
        }
        next.preserves(&self.structure)?;
        Ok(Some(next))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// #9070 (R88): a world whose creator revised only where a load's crew stands (`crew`, admitted since #9006)
    /// starts: the two revisions are one physical reading.
    #[test]
    fn i9070_a_revision_of_only_a_loads_crew_is_compatible_and_a_world_holding_one_starts() {
        let bytes = include_str!("../../../../../content/kinds/construction/deck_beam.json");
        let first = replica::rules::json::parse(bytes).unwrap();
        let mut second = first.clone();
        if let Json::Obj(rows) = &mut second {
            let crew = rows.iter_mut().find(|(k, _)| k == "crew").unwrap();
            crew.1 = replica::rules::json::parse(
                r#"{"carry_mm": [[0, 0, -700], [0, 0, 700]], "put_off_mm": 500}"#,
            )
            .unwrap();
        }
        assert!(Physical::compatible(&first, &second));
        let k = first.get("kind").and_then(Json::str).unwrap().to_owned();
        let read = Physical::read(
            &Arc::new(Json::Obj(Vec::new())),
            vec![(k.clone(), first), (k, second)],
        );
        assert!(read.consistent().is_ok());
    }

    /// Every entry of the library, by its kind.
    fn library() -> Json {
        fn under(at: &std::path::Path, all: &mut Vec<(String, Json)>) {
            for f in std::fs::read_dir(at).unwrap().map(|f| f.unwrap().path()) {
                if f.is_dir() {
                    under(&f, all);
                } else if f.extension().is_some_and(|e| e == "json")
                    && let Ok(e) =
                        replica::rules::json::parse(&std::fs::read_to_string(&f).unwrap())
                    && let Some(k) = e.get("kind").and_then(Json::str)
                {
                    all.push((k.to_owned(), e.clone()));
                }
            }
        }
        let mut all = Vec::new();
        let kinds = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../content/kinds");
        under(std::path::Path::new(kinds), &mut all);
        Json::Obj(all)
    }

    /// #11640: a creator's plan that its Souls could never finish is refused as it is defined, and says what to change. The
    /// library's own plans all pass.
    #[test]
    fn i11640_a_plan_that_no_crew_could_build_is_refused_as_it_is_defined() {
        let boot = Arc::new(library());
        let own = Physical::read(&boot, Vec::new());
        let worked = steps::worked_kinds(&own.entries);
        let built = |e: &Json| {
            let children = e.get("children").and_then(Json::obj).unwrap_or_default();
            let mut kinds = children.iter().filter_map(|(_, c)| c.get("kind")?.str());
            kinds.any(|k| worked.contains(k))
        };
        let mut plans = 0;
        for (k, e) in boot.obj().unwrap().iter().filter(|(_, e)| built(e)) {
            assert_eq!(own.buildable(k, e), Ok(()));
            plans += 1;
        }
        assert!(plans > 3, "{plans}");

        let define = |change, but| {
            let next = shade(&boot, change, but);
            let plan = next.entries.get("mine:shade_site").unwrap();
            next.validate("mine:shade_site", plan)
                .err()
                .unwrap_or_default()
        };
        assert_eq!(define(("", "", ""), ""), "");
        let says = |change, but, words: &str| {
            let said = define(change, but);
            assert!(said.contains(words), "{said}");
        };
        let two = r#""n":29,"type":"int","unit":"count","default":2"#;
        let one = r#""n":29,"type":"int","unit":"count","default":1"#;
        says(("timber_rail", two, one), "", "state.carry_crew");
        let crew = r#""crew":{"kind":"mars:carry_activity","most":2}"#;
        says(
            ("timber_bent", crew, ""),
            "",
            "\"crew\": {\"kind\": \"mars:carry_activity",
        );
        let off = (r#""put_off_mm":450"#, r#""put_off_mm":650"#);
        let far = "a carrier 783 mm from the grip";
        says(("timber_rail", off.0, off.1), "", far);
        for but in ["timber_bent", "shade_cloth"] {
            let first = format!("mine:{but}, which is not defined here: define the parts");
            says(("", "", ""), but, &first);
        }

        // Whichever of the two activities the plan lists first, or only a take-apart: the holders are a carry's crew.
        let build = r#""build":{"kind":"mars:carry_activity","most":1}"#;
        let take = r#""take_apart":{"kind":"mars:take_apart_activity","most":1}"#;
        let (both, turned) = (format!("{build},{take}"), format!("{take},{build}"));
        for now in [turned.as_str(), take] {
            let listed = ("shade_site", both.as_str(), now);
            assert_eq!(define(listed, ""), "");
            let next = shade_with(&boot, &[listed, ("timber_bent", crew, "")], "");
            let plan = next.entries.get("mine:shade_site").unwrap();
            let said = next.validate("mine:shade_site", plan).unwrap_err();
            assert!(said.contains("{\"kind\": \"mars:carry_activity"), "{said}");
        }
        // One kind that will do is enough for a place that takes several.
        let cloth = r#""kinds":["mars:shade_cloth"]"#;
        let several = r#""kinds":["mine:nobody","mars:shade_cloth"]"#;
        assert_eq!(define(("shade_site", cloth, several), ""), "");
        // Its carriers' reach is to where a hand holds: nearer its middle than a grip 5 cm from its end is.
        let grips = [
            ("timber_rail", "[0,50,-1400]", "[0,50,-1500]"),
            ("timber_rail", "[0,50,1400]", "[0,50,1500]"),
        ];
        let next = shade_with(&boot, &grips, "");
        let plan = next.entries.get("mine:shade_site").unwrap();
        assert_eq!(next.validate("mine:shade_site", plan), Ok(()));
    }

    /// #11640: a rail whose creator says nothing of where its carriers stand is carried from beside it, as the library's own
    /// rail says of itself; what is said counts, and what joins no standing part is carried by its ends as ever. No part
    /// of the library is read otherwise than it says.
    #[test]
    fn i11640_a_part_that_joins_standing_ones_is_carried_from_beside_when_its_entry_does_not_say() {
        let boot = Arc::new(library());
        assert_eq!(
            Physical::read(&boot, Vec::new()).entries.to_json(),
            boot.to_json()
        );
        let said = |next: &Physical, k: &str| {
            let entry = next.entries.get(k).unwrap();
            let crew = replica::kinds::crew::Crew::read(entry).unwrap()?;
            let load = sim::activity::carry::Load::of(entry).unwrap();
            assert_eq!(steps::carries_out_of_reach(&load, entry), None);
            Some((crew.carry_mm?, crew.put_off_mm?))
        };
        let own = r#""crew":{"carry_mm":[[0,0,-963],[0,0,963]],"put_off_mm":450},"#;
        let as_said = shade(&boot, ("", "", ""), "");
        let library = said(&as_said, "mine:timber_rail");
        assert_eq!(library, Some(([[0, 0, -963], [0, 0, 963]], 450)));
        let unsaid = shade(&boot, ("timber_rail", own, ""), "");
        let beside = said(&unsaid, "mine:timber_rail");
        assert_eq!(beside, Some(([[0, 0, -959], [0, 0, 959]], 450)));
        // Beside a wide one they stand clear of its side: 0.2 m to its edge and a body's half, and a walk's end.
        let wide = r#""bounds_mm":[400,100,3100]"#;
        let changed = [
            ("timber_rail", own, ""),
            ("timber_rail", r#""bounds_mm":[100,100,3100]"#, wide),
        ];
        let beside = said(&shade_with(&boot, &changed, ""), "mine:timber_rail");
        assert_eq!(beside.map(|(_, off)| off), Some(550));
        // By a short one they keep room for two bodies on one side. Where its width takes most of their reach, that much farther
        // out than its grips is too far, and it is carried by its ends.
        let short = |wide: i64, grip: i64| {
            let bounds = format!(r#""bounds_mm":[{wide},100,1200]"#);
            let [back, front, l, r] =
                [-grip, grip, 100 - grip, grip - 100].map(|z| format!("[0,50,{z}]"));
            let changed = [
                ("timber_rail", own, ""),
                ("timber_rail", r#""bounds_mm":[100,100,3100]"#, &*bounds),
                ("timber_rail", "[0,50,-1400]", &*back),
                ("timber_rail", "[0,50,1400]", &*front),
                ("timber_rail", "[0,50,-500]", &*l),
                ("timber_rail", "[0,50,500]", &*r),
            ];
            said(&shade_with(&boot, &changed, ""), "mine:timber_rail")
        };
        let narrow = Some(([[0, 0, -330], [0, 0, 330]], 450));
        assert_eq!(short(100, 450), narrow);
        assert_eq!(short(540, 200), None);
        assert_eq!(said(&unsaid, "mine:shade_cloth"), None);
        assert_eq!(said(&unsaid, "mine:timber_bent"), None);
    }

    /// The small shade as a creator would define it, under names of their own and without `but`, `change`d in one place of
    /// one part: that part, what stands there, and what is written in its place.
    fn shade(boot: &Arc<Json>, change: (&str, &str, &str), but: &str) -> Physical {
        shade_with(boot, &[change], but)
    }

    /// [`shade`], changed in several places.
    fn shade_with(boot: &Arc<Json>, changes: &[(&str, &str, &str)], but: &str) -> Physical {
        let parts = ["timber_bent", "timber_rail", "shade_cloth", "shade_site"];
        let records = parts.into_iter().filter(|k| *k != but).map(|k| {
            let mut text = boot.get(&format!("mars:{k}")).unwrap().to_json();
            for (_, was, now) in changes.iter().filter(|c| c.0 == k) {
                assert!(text.contains(was), "{text}");
                text = text.replacen(was, now, 1);
            }
            for part in parts {
                text = text.replace(&format!("mars:{part}"), &format!("mine:{part}"));
            }
            let entry = replica::rules::json::parse(&text).unwrap();
            (format!("mine:{k}"), entry)
        });
        Physical::read(boot, records.collect())
    }
}
