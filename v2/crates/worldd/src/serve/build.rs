//! What this build brings to a world: its kinds and entries, and the courses it runs.

use super::*;

/// What a loader's facts file gives a world: its header, its import part and its ground. Its walkers' town is built
/// by `serve` from the world as its log leaves it, once (#3672).
pub(crate) struct Built {
    pub(crate) header: replica::effects::Header,
    /// The import encoded as the log's first part: only `seed` writes it (and tests read it), so a build `serve`
    /// starts from leaves it empty (M16, #5515): 16.8 MB of an Eden-content world, held for the world's life unread.
    pub(crate) part: Vec<u8>,
    pub(crate) ground: Id,
    pub(super) root: Id,
    /// The world's rules (T2), for the engine's own acts (C2).
    pub(crate) rules: replica::tree::Rules,
    /// The kind lines and boot body admissions the creator's client keeps (G7b, #3477).
    pub(super) kinds_text: String,
    /// A Soul's body kind, its full name (C3).
    pub(crate) body_kind: String,
    /// The importer’s existing immutable name dictionary, shared once with the off-clock sync worker.
    pub(super) public_names: Arc<worldd::views::names::PublicNames>,
    /// The activity kinds the engine runs (C30): the conversation's, then the entries'.
    pub(crate) activities: Vec<ActivityKind>,
    /// The world's stock (#4837): its stocked containers and its libraries' words, from its folder's `stock.json`.
    pub(super) stock: worldd::stock::World,
    /// The kinds this build pins that the world's header does not, as [`adopt`] left them unpaired (#4954).
    pub(super) anew: Vec<String>,
    /// Whether each entry's kind can be carried (#5983), as the import read them: set beside every tree a start builds.
    pub(crate) carried: BTreeMap<String, bool>,
    /// What its facts say of the points their things list, for the start's geometry (#10458).
    pub(crate) laid: Arc<import_eden::FactPlaces>,
    /// The bodies the world admits, by which the start's geometry knows how wide each Soul is: set by `serve` (#11141).
    pub(super) catalogue: skills::wear::Catalogue,
    /// What this start found of the boxes its things get for the first time, for its maps and its log alike (#12015).
    pub(crate) judged: Arc<worldd::decks::Once>,
}

/// The conversation's kind (E26, #3329), as its fixture writes it.
pub(super) fn conversation() -> R<ActivityKind> {
    let bytes = fixture_bytes(include_str!(
        "../../../replica/fixtures/activities/conversation.diag"
    ))
    .map_err(refusal)?;
    let v = decode(&bytes).map_err(|e| format!("the conversation's kind: {e:?}"))?;
    ActivityKind::from_value(&v.value).map_err(refusal)
}

/// The give's kind (0.133 R4), as its fixture writes it: an offer that hands a held thing over when accepted.
fn give() -> R<ActivityKind> {
    let bytes = fixture_bytes(include_str!(
        "../../../replica/fixtures/activities/give.diag"
    ))
    .map_err(refusal)?;
    let v = decode(&bytes).map_err(|e| format!("the give's kind: {e:?}"))?;
    ActivityKind::from_value(&v.value).map_err(refusal)
}

/// Seats a thing's entry declares that its own shape has none of (#4092): a thing that borrows another kind's entry (a
/// Mars tier names `eden:bench`, a toilet `eden:toilet`) sits at its own slots of those numbers (field 13, its def's
/// geometry), so an entry seat it has no slot for is not offered (`import_eden::body_slots`).
#[derive(Debug, PartialEq, Eq)]
pub(super) struct NotOnThing {
    pub(super) thing: Id,
    /// The entry the thing names.
    pub(super) entry: String,
    /// The entry's slots the thing does not offer, by number.
    pub(super) slots: Vec<u64>,
    /// The thing's own slots, by number: none when its def has no slots at all.
    pub(super) own: Vec<u64>,
}

/// Every [`NotOnThing`] in `tree`, by thing: the body slots `import_eden::body_slots` counts as declared and leaves
/// out, so `serve`'s seats line accounts for every declared slot.
pub(super) fn not_on_things(
    tree: &replica::tree::Tree,
    kinds: &[(String, Json)],
) -> Vec<NotOnThing> {
    let (found, _) = import_eden::body_slots(tree, kinds);
    let offered: std::collections::BTreeSet<(Id, u64)> =
        found.iter().map(|s| (s.thing, s.slot)).collect();
    // Each entry's body slots by number, read once: the entry read as its own kind's, so nothing is borrowed.
    let mut declared: BTreeMap<String, Vec<u64>> = BTreeMap::new();
    let mut out = Vec::new();
    let mut next = vec![tree.root()];
    while let Some(h) = next.pop() {
        next.extend(tree.children(h).unwrap_or(&[]));
        let Some(n) = tree.node(h) else { continue };
        let entry = import_eden::entry_name(n.kind().as_str(), n.fields());
        // A thing of its entry's own kind borrows nothing: every slot its entry declares is offered.
        if entry == plain(n.kind().as_str()) {
            continue;
        }
        let all = declared.entry(entry.to_owned()).or_insert_with(|| {
            import_eden::body_slots_of(n.id(), entry, &BTreeMap::new(), kinds)
                .iter()
                .map(|s| s.slot)
                .collect()
        });
        let slots: Vec<u64> = all
            .iter()
            .copied()
            .filter(|s| !offered.contains(&(n.id(), *s)))
            .collect();
        if slots.is_empty() {
            continue;
        }
        let own = match n.fields().get(&import_eden::F_SLOTS) {
            Some(Value::Array(rows)) => rows
                .iter()
                .filter_map(|r| match r {
                    Value::Array(r) => match r.first() {
                        Some(Value::Uint(u)) => Some(*u),
                        _ => None,
                    },
                    _ => None,
                })
                .collect(),
            _ => Vec::new(),
        };
        out.push(NotOnThing {
            thing: n.id(),
            entry: entry.to_owned(),
            slots,
            own,
        });
    }
    out.sort_by_key(|t| t.thing);
    out
}

/// The served activities' file in a world's folder, beside `world.kinds`: `gatewayd --entries` serves it with the
/// entries (`v2/crates/gatewayd/src/entries.rs`).
pub const ACTIVITIES_FILE: &str = "activities.json";

/// Where `worldd serve` keeps [`courses`]' answer for its facts and entries (S5): `<world>/facts.courses`.
pub(super) static COURSES_CACHE: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

/// The cache's format and the meaning of what it holds: bump it whenever [`courses`], the punts' moorings or the
/// rides' courses (`sim::courses`), or [`import_eden::kind_name`] change what they give, so a cache from before is
/// never read as now's. The build's own hash is in the key too ([`build_id`]), so a deploy of a new build computes them
/// again.
const COURSES_FORMAT: &str = "souls/facts-courses/3";

/// The facts with their punts' moorings, their rides' courses and the entries' own kinds (`worldd::courses`).
pub(super) fn courses(facts: &str, entries: &[(String, Json)]) -> R<String> {
    worldd::courses::facts(facts, entries, stamp)
}

/// This build's id: the launcher's hash (`WORLDD_BUILD`), else the crate's version with this program's length and
/// modification time (S12), read from its metadata only, so `worldd seed` keeps [`courses`] under the key the
/// launched world reads and every start of the same binary agrees. Hashing the binary's bytes instead cost about 10 s
/// per start for a debug build.
pub(super) fn build_id() -> String {
    static ID: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    ID.get_or_init(|| {
        std::env::var("WORLDD_BUILD").unwrap_or_else(|_| {
            let version = env!("CARGO_PKG_VERSION");
            std::env::current_exe()
                .and_then(std::fs::metadata)
                .map(|m| {
                    let at = m
                        .modified()
                        .ok()
                        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                        .map_or(0, |d| d.as_nanos());
                    format!("{version}-{}-{at}", m.len())
                })
                .unwrap_or_else(|_| version.to_owned())
        })
    })
    .clone()
}

/// This program, to be started again as it runs now: on Linux by its own process, also after a deploy put another file
/// in its place.
pub(super) fn this_program() -> Option<PathBuf> {
    if cfg!(target_os = "linux") {
        return Some("/proc/self/exe".into());
    }
    std::env::current_exe().ok()
}

/// The cache key of `facts` and `entries` for this build.
pub(super) fn courses_key(facts: &str, entries: &[(String, Json)]) -> String {
    let build = build_id();
    let mut key = format!(
        "{COURSES_FORMAT}.{build}.{}",
        to_hex(&sha256(facts.as_bytes()))
    );
    for (k, e) in entries {
        key.push('.');
        key.push_str(&to_hex(&sha256(format!("{k}\0{}", e.to_json()).as_bytes())));
    }
    to_hex(&sha256(key.as_bytes()))
}

/// [`courses`] once per facts, entries and build (S5, 0.133): its answer is a function of them alone, so `worldd serve`
/// keeps it in `cache` (`<key> <SHA-256 of the text>`, then the text), and a start with the same reads it back. A
/// cache that is missing, of other facts, entries or build, or torn (its text not its hash) is computed again, and
/// rewritten synced (`view_out::write_whole`). Returns the text and whether it came from the cache.
pub(super) fn courses_cached(
    cache: Option<&Path>,
    facts: &str,
    entries: &[(String, Json)],
) -> R<(String, bool)> {
    let Some(path) = cache else {
        return Ok((courses(facts, entries)?, false));
    };
    let key = courses_key(facts, entries);
    if let Ok(text) = std::fs::read_to_string(path)
        && let Some((head, out)) = text.split_once('\n')
        && let Some((k, hash)) = head.split_once(' ')
        && k == key
        && hash == to_hex(&sha256(out.as_bytes()))
    {
        return Ok((out.to_owned(), true));
    }
    let out = courses(facts, entries)?;
    let kept = format!("{key} {}\n{out}", to_hex(&sha256(out.as_bytes())));
    // Best effort: a world that cannot keep it computes it at its next start too.
    if let Err(e) = view_out::write_whole(path, kept.as_bytes()) {
        eprintln!("worldd: the facts' courses are not kept: {}", refusal(e));
    }
    Ok((out, false))
}

/// #8928, #8951: the line a world prints once at start for `rules` (`which`: the entries' kinds its writes are asked
/// by, or the loaded kinds its commits are checked by): each plain name two or more of them hold. In the entries'
/// kinds no plain-name lookup finds a kind by such a name (the index leaves it out); in the loaded kinds, the pins a
/// resumed world or a fork keeps, the entry a thing borrows by it is still found, as the rules were built
/// ([`replica::tree::Rules::lends`], #9029, #9050). None when every plain name has one kind.
pub(super) fn shared_line(which: &str, rules: &replica::tree::Rules) -> Option<String> {
    let shared = rules.shared();
    (!shared.is_empty()).then(|| format!("{which} sharing a plain name: [{}]", shared.join(", ")))
}

pub(super) fn build(facts: &str, entries: &[(String, Json)]) -> R<Built> {
    build_stocked(facts, entries, None, true)
}

/// [`build`] with the world's stock (#4837, `worldd::stock`): its containers' piles worked out from the facts, and
/// each placed copy of a yielded kind given its row's fields in the import. `part`: the import encoded as
/// [`Built::part`] (`seed`'s first record), or left empty (`serve`, which never reads it).
pub(super) fn build_stocked(
    facts: &str,
    entries: &[(String, Json)],
    stock: Option<&worldd::stock::Data>,
    part: bool,
) -> R<Built> {
    build_from(
        COURSES_CACHE.get().map(PathBuf::as_path),
        facts,
        entries,
        stock,
        part,
    )
}

/// [`build`] with its facts' courses kept in `cache` (S5).
pub(crate) fn build_with(
    cache: Option<&Path>,
    facts: &str,
    entries: &[(String, Json)],
) -> R<Built> {
    build_from(cache, facts, entries, None, true)
}

pub(super) fn build_from(
    cache: Option<&Path>,
    facts: &str,
    entries: &[(String, Json)],
    stock: Option<&worldd::stock::Data>,
    part: bool,
) -> R<Built> {
    let (prepared, kept) = courses_cached(cache, facts, entries)?;
    stamp("facts: courses");
    // A kind whose entry joins parts (a rack bay, a beam, a frame stand) takes its slots from its entry (0.135).
    let texts: Vec<(String, String)> = entries
        .iter()
        .map(|(k, e)| (k.clone(), e.to_json()))
        .collect();
    // A kept text that does not load is never the start's end: it is computed again.
    let mut im = match import_eden::load_with(&prepared, &texts) {
        Err(e) if kept => {
            eprintln!("worldd: the kept facts' courses do not load ({e}); computing them again");
            import_eden::load_with(&courses(facts, entries)?, &texts)?
        }
        im => im?,
    };
    stamp("facts");
    let stock = match stock {
        Some(data) => {
            let w =
                worldd::stock::World::of(data, &json::parse(facts)?, &im.nodes, &im.tree, entries)?;
            // A placed copy of a yielded kind carries its row from the world's start, and a stocked copy starts with
            // its row's count (#6369): both in its import's create.
            for e in &mut im.effects {
                if let replica::effects::Body::Changes(cs) = &mut e.body {
                    for c in cs {
                        if let replica::effects::Change::Create { node, fields, .. } = &mut c.change
                        {
                            if let Some(f) = w.placed.get(node) {
                                fields.extend(f.clone());
                            }
                            if let Some((field, count)) = w.counts.get(node) {
                                fields.insert(*field, count.clone());
                            }
                        }
                    }
                }
            }
            for note in &w.notes {
                println!("stock: left out: {note}");
            }
            stamp("stock");
            w
        }
        None => worldd::stock::World::default(),
    };
    for (k, id) in (0..).map_while(|k| Some((k, *im.nodes.get(&format!("e_punt{k}"))?))) {
        println!(
            "punt: rowing-punt-{} is {}",
            k + 1,
            replica::world_model::show(id)
        );
    }
    let mut activities = vec![conversation()?, give()?];
    activities.extend(activity_kinds(entries)?);
    stamp("activities");
    // R1's replica starts a zone's root as the header's `souls:place` kind (as stream-check's Eden): one here,
    // admitting what the loader's world admits, so the log replays onto an empty replica.
    let root_kind = format!(
        "{{1: \"souls:place\", 2: \"place\", 11: [\"{}\"]}}",
        import_eden::GROUND
    );
    im.rules
        .kinds
        .extend(parse_kinds(&root_kind).map_err(|e| format!("the root's kind: {e:?}"))?);
    // Register and export the same generated body definition; pinned imported definitions keep their bytes.
    let body_kind_text = "{1: \"souls:body\", 2: \"family\", 6: {1: [\"thing\"], 2: [\"thing\"]}}";
    let body = parse_kinds(body_kind_text).map_err(|e| format!("the body's kind: {e:?}"))?;
    let body_kind = body.keys().next().cloned().ok_or("the body's kind")?;
    im.rules.kinds.extend(body);
    let mut boot_body = Vec::new();
    for (name, kind) in im.rules.kinds.iter_mut() {
        if plain(name) == import_eden::GROUND {
            kind.children.insert("body".into());
            boot_body.push(name.clone());
        }
    }
    // Each activity a kind of its own, taken by the ground and by its entry's own thing (B10), as a creator's later
    // definition's is (#7309).
    worldd::activity_kinds::admit(
        &mut im.rules.kinds,
        None,
        entries,
        &activities,
        import_eden::GROUND,
    );
    let mut kinds_text = String::new();
    for line in im
        .kind_lines
        .iter()
        .map(String::as_str)
        .chain([root_kind.as_str(), body_kind_text])
    {
        kinds_text.push_str(line);
        kinds_text.push('\n');
    }
    for name in boot_body {
        kinds_text.push_str(&format!("# souls-boot-body {name}\n"));
        for a in &activities {
            kinds_text.push_str(&format!(
                "# souls-boot-activity {name} {}\n",
                a.name.as_str()
            ));
        }
    }
    // Every kind of things may hold a floor (`import_eden::load_with`), which a kind's own line need not say.
    kinds_text.push_str(&format!(
        "{}{}\n",
        replica::world_model::THINGS_HOLD,
        import_eden::FLOOR
    ));
    kinds_text.push_str(&format!("{}\n", replica::world_model::TAKES_STOOD));
    let (root, ground) = match (im.nodes.get("world"), im.nodes.get("ground")) {
        (Some(r), Some(g)) => (*r, *g),
        _ => return Err("the facts have no world or no ground".into()),
    };
    let header = import_eden::header(root, &im.rules)?;
    let part = match part {
        true => encode(&Value::Map(
            [
                (1, Value::Bytes(header.hash().to_bytes())),
                (
                    2,
                    Value::Array(im.effects.iter().map(Effect::to_value).collect()),
                ),
            ]
            .into(),
        ))
        .map_err(|e| e.to_string())?,
        false => Vec::new(),
    };
    let carried = im.tree.carried_kinds().clone();
    let mut rules = im.rules;
    // #9050: the entry a thing borrows is the one these kinds, read from the entries as the world's writes read them,
    // hold by its plain name, whatever pins `adopt` or a fork's kept revisions add to them later.
    rules.lend_as_built();
    Ok(Built {
        header,
        part,
        ground,
        root,
        rules,
        kinds_text,
        body_kind,
        public_names: Arc::new(im.texts),
        activities,
        stock,
        anew: Vec::new(),
        carried,
        laid: Arc::new(im.laid),
        catalogue: Default::default(),
        judged: Arc::default(),
    })
}

/// The owner of each kind a header pins, `<full pin> <owner>` a line (K16): kept beside the world's header as
/// `header.kinds`, so a later build pairs a kind it changed with the world's revision only when both are owned alike.
fn owners_text(built: &Built) -> String {
    built
        .header
        .kinds
        .iter()
        .filter_map(|k| {
            Some(format!(
                "{} {}\n",
                k.as_str(),
                built.rules.kinds.get(k.as_str())?.owner
            ))
        })
        .collect()
}

/// [`owners_text`] read back. A missing or unreadable file gives none, and then no kind is paired.
pub(crate) fn owners(dir: &Path) -> BTreeMap<String, String> {
    owners_in(&std::fs::read_to_string(dir.join("header.kinds")).unwrap_or_default())
}

/// [`owners`] of the file's text.
pub(crate) fn owners_in(text: &str) -> BTreeMap<String, String> {
    text.lines()
        .filter_map(|l| l.split_once(' '))
        .map(|(k, o)| (k.to_owned(), o.to_owned()))
        .collect()
}

/// Keeps `header`, of `built`'s kinds, as the world's own (K16): `header.kinds`, then `header`, each written whole.
pub(super) fn keep_header(dir: &Path, built: &Built, header: &Header) -> R<()> {
    view_out::write_whole(&dir.join("header.kinds"), owners_text(built).as_bytes())
        .map_err(refusal)?;
    view_out::write_whole(&dir.join("header"), header.stored()).map_err(refusal)
}

/// This build's header as a seed wrote it for a world whose log began with `records` records ([`worldd::seed_parts`]),
/// or, for none, as it was before a header said how many.
pub(super) fn as_seeded(built: &Built, records: Option<u64>) -> R<Header> {
    match records {
        Some(n) => built.header.beginning(n).map_err(refusal),
        None => Ok(built.header.clone()),
    }
}
