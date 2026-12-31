//! A world served by another build than wrote it: what is taken over, what is renamed, what is added.

use super::*;

/// The world's own header (K16, 0.133): the one its log's parts name, kept in `<dir>/header` since the seed wrote it.
/// A build never rebuilds it, so a change to how code or entries become kinds no longer refuses an existing world
/// (`header-mismatch`, twice on Eden on 23 Nov). A world seeded before K16 keeps no header file: this build's is its
/// own only if its log names it, and is then kept (`header-missing` otherwise). What is still checked, and why:
///
/// - its hash is the one the log's parts name (`header-mismatch`; each part names its header, and replay refuses a
///   part naming another), from the newest part (the import's on a fresh world; a tick's is small, the import's may be
///   megabytes). A log compacted to a checkpoint with nothing written since holds no part: then this is not checked;
/// - its schema is one this build applies ([`Header::read`]'s `schema-unknown`): the effects are read by it;
/// - its lineage and zone are the world's, as the facts' root and `world.json`'s name give them
///   (`world-identity-mismatch`): not another world's.
///
/// Its kinds may differ from this build's: [`adopt`] reconciles them, with the owners `header.kinds` keeps.
pub(super) fn own_header(
    dir: &Path,
    built: &Built,
    records: &[Vec<u8>],
) -> R<(Header, BTreeMap<String, String>)> {
    let named = match records.iter().rev().find(|b| !recorder::is_input(b)) {
        Some(bytes) => Some(replica::effects::Part::read(bytes).map_err(refusal)?.header),
        None => None,
    };
    let path = dir.join("header");
    let header = match std::fs::read(&path) {
        Ok(bytes) => Header::read(&bytes).map_err(refusal)?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            // A header does not say it is lost: whichever this build seeds that the log names. A log begins with few
            // records, each of its import's largest size (`seed_parts`).
            let mut seeds = std::iter::once(None).chain((1..=64).map(Some));
            let Some(header) = seeds.find_map(|n| {
                as_seeded(built, n)
                    .ok()
                    .filter(|h| named.as_ref() == Some(&h.hash().to_bytes()))
            }) else {
                return Err(format!(
                    "header-missing: the log names header {}, the world keeps none, and this build's is {}: \
                     reseed the world",
                    named.as_deref().map_or("none".into(), to_hex),
                    to_hex(&built.header.hash().to_bytes())
                ));
            };
            keep_header(dir, built, &header)?;
            println!("header: kept this build's, the one the log names");
            header
        }
        Err(e) => return Err(io(&path)(e)),
    };
    if let Some(named) = named
        && header.hash().to_bytes() != named
    {
        return Err(format!(
            "header-mismatch: {} is header {}, the log names {}",
            path.display(),
            to_hex(&header.hash().to_bytes()),
            to_hex(&named)
        ));
    }
    if header.zone != built.root || header.lineage != built.header.lineage {
        return Err("world-identity-mismatch: the header is another world's".into());
    }
    Ok((header, owners(dir)))
}

/// Serves the built world under its own `header` (K16). A kind this build pins by another revision than the header
/// (its definition changed in code or in an entry) is paired with the header's by plain name, when each side has
/// exactly one unmatched revision of that name and `owners` (the world's `header.kinds`) gives the world's revision
/// this build's owner: its rules are this build's definition under the header's pin, and the activity and body kinds
/// the engine makes and `world.kinds`' boot activity lines name the header's pin. `world.kinds`' kind lines and boot
/// targets keep this build's defined pins, so the creator's client still loads it. Any other unmatched revision is not
/// guessed: one only this build pins cannot be made in this world until it is reseeded (`kind-not-in-header`, per
/// act); one only the header pins has no rules (`kind-unknown`, per act). When the header is this build's, nothing
/// changes. Prints what differs, each paired pin in full, and returns the world's pins with no definition here (the
/// entries upgrade refuses a change that leaves one, `entries_upgrade`).
pub(crate) fn adopt(
    built: &mut Built,
    header: Header,
    owners: &BTreeMap<String, String>,
) -> Vec<String> {
    if as_seeded(built, header.begins_with()).is_ok_and(|h| h.stored() == header.stored()) {
        built.header = header;
        return Vec::new();
    }
    let unmatched = |of: &Header, by: &Header| -> BTreeMap<String, Vec<String>> {
        let mut m: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for k in of.kinds.iter().filter(|k| !by.kinds.contains(k)) {
            m.entry(plain(k.as_str()).to_owned())
                .or_default()
                .push(k.as_str().to_owned());
        }
        m
    };
    let (mut world, mut build) = (
        unmatched(&header, &built.header),
        unmatched(&built.header, &header),
    );
    // This build's pin -> the world's, for each plain name with one unmatched revision on each side, owned alike.
    let mut renames = BTreeMap::new();
    for (name, ours) in &build {
        if let (Some(theirs), [ours]) = (world.get(name), ours.as_slice())
            && let [theirs] = theirs.as_slice()
            && let Some(kind) = built.rules.kinds.get(ours).cloned()
            && owners.get(theirs) == Some(&kind.owner)
        {
            built.rules.kinds.insert(theirs.clone(), kind);
            renames.insert(ours.clone(), theirs.clone());
        }
    }
    for (ours, theirs) in &renames {
        build.remove(plain(ours));
        world.remove(plain(theirs));
    }
    renamed(built, &renames);
    let list =
        |m: &BTreeMap<String, Vec<String>>| m.values().flatten().cloned().collect::<Vec<_>>();
    let (anew, unknown) = (list(&build), list(&world));
    built.anew.clone_from(&anew);
    let taken: Vec<String> = renames
        .iter()
        .map(|(ours, theirs)| format!("{theirs} as {ours}"))
        .collect();
    println!(
        "header: the world's own {}, not this build's {}; {} kinds taken at the world's revision [{}]; {} this build \
         pins that the world cannot make until it is reseeded [{}]; {} of the world's with no definition here [{}]",
        to_hex(&header.hash().to_bytes()),
        to_hex(&built.header.hash().to_bytes()),
        taken.len(),
        taken.join(", "),
        anew.len(),
        anew.join(", "),
        unknown.len(),
        unknown.join(", ")
    );
    built.header = header;
    unknown
}

/// The activity and body kinds the engine makes, and `world.kinds`' boot activity lines, by the world's pin of each
/// kind `renames` takes at the world's revision (this build's pin to the world's).
pub(super) fn renamed(built: &mut Built, renames: &BTreeMap<String, String>) {
    if renames.is_empty() {
        return;
    }
    for a in &mut built.activities {
        if let Some(k) = renames.get(a.name.as_str()).and_then(|k| Name::new(k)) {
            a.name = k;
        }
    }
    if let Some(k) = renames.get(&built.body_kind) {
        built.body_kind = k.clone();
    }
    built.kinds_text = built
        .kinds_text
        .lines()
        .map(|l| {
            match l
                .strip_prefix("# souls-boot-activity ")
                .and_then(|p| p.split_once(' '))
            {
                Some((target, a)) => format!(
                    "# souls-boot-activity {target} {}\n",
                    renames.get(a).map_or(a, String::as_str)
                ),
                None => format!("{l}\n"),
            }
        })
        .collect();
    // #7412: a thing's kind taken at the world's revision is listed by both pins, so a creator's copy, which keys the
    // text's kind lines by this build's pins, checks a place in a thing that holds the world's pin as the world does
    // (`replica::world_model::take_revisions`). Activities have their boot lines above.
    for (ours, theirs) in renames {
        if built
            .rules
            .kinds
            .get(theirs)
            .is_some_and(|k| k.owner != "activity")
        {
            built
                .kinds_text
                .push_str(&format!("# souls-kind-taken {theirs} {ours}\n"));
        }
    }
}

/// The kinds the release knows and this world does not have (#11113, `import_eden::known`): each has its rules here and
/// its line in the kinds text, and none is of the world until its creator has it defined by its pin (`replica::edit`).
/// One of a name the world has already, by any pin, is the world's. A pin written in the world when a release knew
/// the kind by another keeps its rules. `tree` is the world as its log leaves it.
pub(crate) fn known_kinds(built: &mut Built, tree: &replica::tree::Tree) -> Result<(), String> {
    use replica::world_model::{known_kinds, take_known, things_admit};
    let defined: Vec<String> = replica::kinds::defined::nodes(tree)
        .into_iter()
        .map(|(_, full, _)| full)
        .collect();
    let has: std::collections::BTreeSet<String> =
        (built.header.kinds.iter().map(|k| plain(k.as_str())))
            .chain(built.rules.kinds.keys().map(|k| plain(k)))
            .map(str::to_owned)
            .collect();
    let text: String = import_eden::known::known()?
        .iter()
        .filter(|k| !has.contains(plain(&k.pin)))
        .map(import_eden::known::Known::line)
        .collect();
    let mut known = known_kinds(&text).map_err(|e| format!("the known kinds: {e:?}"))?;
    things_admit(&mut known, import_eden::FLOOR);
    take_known(
        defined.iter().map(String::as_str),
        &known,
        &mut built.rules.kinds,
    );
    built.kinds_text.push_str(&text);
    built.rules.kinds.append(&mut known);
    Ok(())
}

/// The kinds the release added to a running world (#4954): those of its entries (an entry's kind, or its activity's,
/// `<kind>_activity`) that this build pins and the world's header does not, by any revision ([`Built::anew`]), because
/// the release's entries upgrade added the entry after the world was seeded (`entries_upgrade`). A new revision of a
/// kind the header pins is not one: [`adopt`] pairs it or leaves it unpaired on purpose (another owner, or none kept),
/// and it stays unmade here (`kind-not-in-header`, per act). The header is fixed for the world's life, so an added kind
/// is pinned the way a creator's is (#3697): by a definition in the world's history, a `souls:kind` node at the zone's
/// root naming the pin, which the engine writes at this start's first tick (`answers::Config::define`) and every copy
/// then applies things and activities of. Its rules are the entry's, which the world's entries keep.
///
/// `tree` is the world as its log leaves it. A kind it defines already (an earlier start wrote it) is not written
/// again. One whose entry the release changed since (a pin of the same plain name an earlier start defined, with no
/// other pinned here) is taken at the world's revision, as [`adopt`] takes a header's: its rules are this build's
/// definition under the world's pin, and its activity is made by that pin, so a member of one open across the restart
/// keeps its rules. A creator's definition is never taken so, nor written over: an added kind whose entry's plain name
/// (`namespace:name`) a creator's definition holds is not defined, and the start says so (`kinds.added-clash`, #6802).
/// Returns the pins to define, in pin order.
pub(crate) fn added_kinds(
    built: &mut Built,
    tree: &replica::tree::Tree,
    entries: &[(String, Json)],
) -> answers::Definitions {
    use replica::kinds::defined;
    let entry_of = |pin: &str| {
        let p = plain(pin);
        entries
            .iter()
            .find(|(k, _)| k == p || p.strip_suffix("_activity") == Some(k.as_str()))
            .map(|(k, _)| k.as_str())
    };
    // Each definition's name, and whether a start wrote it (a creator's reads as a creator's record).
    let defined: Vec<(String, bool)> = defined::nodes(tree)
        .into_iter()
        .map(|(_, n, bytes)| {
            let started = defined::stored(&n, &bytes).is_none();
            (n, started)
        })
        .collect();
    let mut renames = BTreeMap::new();
    let mut out = Vec::new();
    for ours in std::mem::take(&mut built.anew) {
        let in_header = built
            .header
            .kinds
            .iter()
            .any(|k| plain(k.as_str()) == plain(&ours));
        let Some(kind) = entry_of(&ours).filter(|_| !in_header) else {
            built.anew.push(ours);
            continue;
        };
        if defined.iter().any(|(d, _)| *d == ours) {
            continue;
        }
        // A creator's kind of the same plain name is the world's (#6802): the release's is not defined beside it, and
        // stays unmade here (`kind-not-in-header`, per act).
        if defined
            .iter()
            .any(|(d, started)| !*started && plain(d) == kind)
        {
            println!(
                "kinds.added-clash: {}: the world's creator defined it",
                plain(&ours)
            );
            built.anew.push(ours);
            continue;
        }
        let theirs: Vec<&String> = defined
            .iter()
            .filter(|(d, started)| {
                *started && plain(d) == plain(&ours) && !built.rules.kinds.contains_key(d.as_str())
            })
            .map(|(d, _)| d)
            .collect();
        if let [theirs] = theirs.as_slice()
            && let Some(kind) = built.rules.kinds.get(&ours).cloned()
        {
            built.rules.kinds.insert((*theirs).clone(), kind);
            renames.insert(ours, (*theirs).clone());
            continue;
        }
        let Some(name) = Name::new(&ours) else {
            continue;
        };
        out.push(name);
    }
    renamed(built, &renames);
    let taken: Vec<String> = renames
        .iter()
        .map(|(ours, theirs)| format!("{theirs} as {ours}"))
        .collect();
    println!(
        "kinds added since the world's header: {} to define at the first tick [{}]; {} defined already, taken at the \
         world's revision [{}]",
        out.len(),
        out.iter().map(Name::as_str).collect::<Vec<_>>().join(", "),
        taken.len(),
        taken.join(", ")
    );
    out
}

/// The pins by which this world's forms make things of the kinds the release added to it ([`added_kinds`]): those an
/// earlier start defined in it (`tree`) and those this start defines at its first tick (`define`). An entry's `create`
/// names its kind plainly. The header's kinds are pinned where the world starts (`answers::start`), and it holds none
/// of these, so a make of one would name no revision and be refused (`name-not-pinned`). Each is the revision whose
/// rules this build has: the world's own, where [`added_kinds`] took one.
pub(super) fn added_pins(built: &Built, tree: &replica::tree::Tree, define: &[Name]) -> Vec<Name> {
    let in_header = |k: &str| (built.header.kinds.iter()).any(|h| plain(h.as_str()) == plain(k));
    replica::kinds::defined::nodes(tree)
        .into_iter()
        // A creator's own definition keeps its record, and is made by its full name.
        .filter(|(_, _, record)| record.is_empty())
        .filter_map(|(_, full, _)| Name::new(&full))
        .chain(define.iter().cloned())
        .filter(|k| built.rules.kinds.contains_key(k.as_str()) && !in_header(k.as_str()))
        .collect()
}

/// Exact release-marker bindings (#7848), from the entries handed to this start's Rules. A marker with no
/// admitted revision, multiple revisions, or authored bytes never borrows a plain-name entry.
pub(super) fn served_kind_bindings(
    built: &Built,
    definitions: Vec<(String, bool)>,
    fresh: &[Name],
    entries: &[(String, Json)],
) -> Json {
    let mut names = BTreeMap::<String, Vec<(String, bool)>>::new();
    for (full, empty) in definitions {
        names
            .entry(plain(&full).to_owned())
            .or_default()
            .push((full, empty));
    }
    for full in fresh {
        names
            .entry(plain(full.as_str()).to_owned())
            .or_default()
            .push((full.as_str().to_owned(), true));
    }
    let bindings = names
        .into_iter()
        .filter_map(|(name, revisions)| {
            let [(full, true)] = revisions.as_slice() else {
                return None;
            };
            if !built.rules.kinds.contains_key(full) || built.anew.contains(full) {
                return None;
            }
            let mut found = entries.iter().filter(|(k, _)| k == &name);
            let (_, entry) = found.next()?;
            if found.next().is_some() {
                return None;
            }
            Some((full.clone(), entry.clone()))
        })
        .collect();
    Json::Obj(vec![
        ("format".into(), Json::Str("souls-kind-bindings/1".into())),
        ("bindings".into(), Json::Obj(bindings)),
    ])
}

/// The resting geometry a world records at start-up for a thing that has none (`Engine::resting_geometry`, #7101),
/// projected into `live`, a map copy only: the writer records these same fields before any body is admitted, and the
/// canonical starting replica, the log mark and the checkpoint selection stay as they are.
pub(super) fn project_resting(
    built: &Built,
    live: &mut Replica,
    entries: &[(String, Json)],
) -> R<()> {
    let catalog =
        worldd::engine::Physical::current(&Arc::new(Json::Obj(entries.to_vec())), live.tree());
    let mut physical_rules = built.rules.clone();
    catalog
        .install(live.tree(), &mut physical_rules)
        .map_err(refusal)?;
    let engine = worldd::engine::Engine::new(
        built.header.clone(),
        physical_rules,
        Vec::new(),
        built.root.scope(),
    )
    .with_stated(
        &catalog.entries,
        worldd::engine::Stated::for_tree(&catalog.entries, live.tree()),
    )
    .with_laid(&built.laid);
    let at = (live.tree(), &built.header, 0);
    let mut geometry = worldd::decks::at_start(&engine, at, Some(&built.catalogue), &built.judged)
        .map_err(refusal)?;
    for (offset, effect) in geometry.iter_mut().enumerate() {
        effect.envelope.sequence = live.version() + offset as u64;
    }
    let projected = replica::effects::Part::of_effects(built.header.hash().to_bytes(), geometry)
        .map_err(refusal)?;
    live.apply(&projected).map_err(refusal)
}

/// The normal restart's movement geometry follows the same validated durable canonical parts as its writer.
/// The reader's initial replica, log mark, mapping and checkpoint selection remain unchanged.
/// `classes` are the body classes whose grounds are cut with them (S12).
pub(crate) fn recovered_towns(
    built: &Built,
    initial: &Replica,
    records: &[Vec<u8>],
    classes: &[replica::kinds::sizes::Size],
    entries: &[(String, Json)],
) -> R<(Town, Town)> {
    let mut live = initial.frozen();
    for bytes in records {
        crate::progress();
        if !recorder::is_input(bytes) {
            let part = replica::effects::Part::read(bytes).map_err(refusal)?;
            live.apply(&part).map_err(refusal)?;
        }
    }
    project_resting(built, &mut live, entries)?;
    let doors = Doors::new(
        built.header.clone(),
        built.rules.clone(),
        live.tree().next(),
    );
    stamp("log applied");
    let towns = Town::with_planner_classes_on(
        live.tree().frozen(),
        built.ground,
        doors,
        sim::ground::START_THREADS,
        classes.iter().copied(),
    )
    .map_err(|e| format!("the recovered town: {e}"))?;
    stamp("town and planner");
    Ok(towns)
}

/// Public, data-only serving support. Only the seed's facts, flattened public entries and optional moves are
/// named; authority, creator metadata, logs and state are deliberately outside this manifest.
pub(super) fn public_boot(dir: &Path, header: &replica::effects::Header) -> R<Vec<u8>> {
    boot_of(dir, &header.kinds, &entry_files(dir)?)
}

/// The files of `<dir>/entries` a manifest names: every one, each a regular JSON file, by name in order.
fn entry_files(dir: &Path) -> R<Vec<String>> {
    let mut names = Vec::new();
    if dir.join("entries").is_dir() {
        for e in std::fs::read_dir(dir.join("entries")).map_err(io(dir))? {
            let path = e.map_err(io(dir))?.path();
            let metadata = std::fs::symlink_metadata(&path).map_err(io(&path))?;
            if !metadata.is_file() || path.extension().is_none_or(|e| e != "json") {
                return Err("template-support-invalid: entries are regular JSON files".into());
            }
            let name = path
                .file_name()
                .and_then(|s| s.to_str())
                .ok_or("template-support-invalid")?;
            names.push(name.to_owned());
        }
    }
    names.sort();
    Ok(names)
}

/// A fork's kinds as its start serves them (#7715): each kind its header pins that this build makes by another
/// revision (how code makes a kind from an unchanged entry changed since) is taken from the fork's kept kinds text,
/// [`KEPT_KINDS`] as the fork wrote it and each start since kept it ([`kept_revisions`]), and read as this build reads
/// its entry (#9078); then [`fork_support`] refuses by name a pin neither this build makes nor the fork keeps.
pub(super) fn fork_kinds(dir: &Path, header: &Header, built: &mut Built) -> R<()> {
    let taken = kept_pins(dir, header, built);
    if !taken.is_empty() {
        let shown: Vec<&str> = taken.iter().map(Name::as_str).collect();
        println!(
            "kinds: {} pinned revisions the fork keeps, read as this build reads their entries [{}]",
            taken.len(),
            shown.join(", ")
        );
    }
    let makes: Vec<Name> = built.header.kinds.iter().cloned().chain(taken).collect();
    fork_support(dir, header, &makes)
}

/// The pins of `header` the fork at `dir` keeps in its [`KEPT_KINDS`] and `built` does not make, given `built`'s rules
/// ([`kept_revisions`]): what its start takes from there, and so what an entries upgrade counts as made too (#10234).
pub(crate) fn kept_pins(dir: &Path, header: &Header, built: &mut Built) -> Vec<Name> {
    let kept = std::fs::read_to_string(dir.join(KEPT_KINDS)).unwrap_or_default();
    kept_revisions(&kept, header, built)
}

/// The kinds a world of `facts` pins with `entries`, by their full names: what an entry's change does to its kind's
/// hash (#10234).
pub(crate) fn pins(facts: &str, entries: &[(String, Json)]) -> R<Vec<Name>> {
    Ok(build_from(None, facts, entries, None, false)?.header.kinds)
}

/// A world's kinds text (`world.kinds`): a fork's, written at the fork from its template and at each start, keeps the
/// line of each kind its header pins by that revision ([`kept_revisions`]), as a kind line or a [`KEPT_LINE`].
pub(super) const KEPT_KINDS: &str = "world.kinds";

/// #9078: the comment a fork's kinds text keeps a pinned revision's line under when this build reads that entry
/// otherwise, `# souls-kind-kept <line>`: kept for the next start, never read as a kind by a creator's copy.
pub(super) const KEPT_LINE: &str = "# souls-kind-kept ";

/// The pins of `header` this build does not make that `kept` (a kinds text, one kind a line, each named on its own as
/// the import names it; a name may have two revisions; a line may be a [`KEPT_LINE`]) holds, by the same revision.
/// Returns the pins taken; a pin `kept` does not hold is left to [`fork_support`]'s refusal.
///
/// #9078: one reading of each entry for every judge of what a place admits. Where this build makes one other revision
/// of the pin's plain name (the entry is this build's to read), the pin's rules are that revision's: this build's
/// reading, as [`adopt`] gives a resumed world's pin. The write reads the world's entries so (its put check and its
/// last check), and the commit, the world's edit check and a creator's copy now read the pin so too: the commit by
/// these rules, a thing borrowing the entry by the one definition its two pins share, and the creator's copy by the
/// text's `# souls-kind-taken <pin> <revision>` line (`replica::world_model::take_revisions`), the revision's own line
/// kept in the text. The pin's kept line stays in the text as a [`KEPT_LINE`], so the next start takes it again and
/// no copy reads it as a kind. Why this build's reading and not the kept one: every write reads the entries as this
/// build does, a resumed world's changed kinds are read so already, and the kept line is only the revision's proof.
///
/// A pin whose plain name this build makes by no other revision, or by several, has no one reading of this build: its
/// rules are its kept line's, with what this build adds to a line of that name (the activities on it, a body on the
/// ground), and its line is put in `built`'s kinds text in place of this build's other revisions of it (#7715).
///
/// #12025: an activity (`<kind>_activity`, pinned by the hash of its entry's roles) has no kind line. The text names it
/// by its pin on its `# souls-boot-activity` line, and that is the proof here. It is this build's activity of the name,
/// made under the header's pin, as [`adopt`] gives a resumed world's; its boot line goes on naming the pin.
pub(crate) fn kept_revisions(kept: &str, header: &Header, built: &mut Built) -> Vec<Name> {
    let missing: Vec<&Name> = header
        .kinds
        .iter()
        .filter(|k| !built.header.kinds.contains(k))
        .collect();
    if missing.is_empty() {
        return Vec::new();
    }
    let lines = |text: &str| -> BTreeMap<String, (String, replica::world_model::Kind)> {
        text.lines()
            .map(|l| l.strip_prefix(KEPT_LINE).unwrap_or(l))
            .filter_map(|l| {
                let (name, kind) = parse_kinds(l).ok()?.into_iter().next()?;
                Some((name, (l.to_owned(), kind)))
            })
            .collect()
    };
    // #12025: the activities the text names, each by its pin: an activity has no line of its own.
    let played: std::collections::BTreeSet<&str> = kept
        .lines()
        .filter_map(|l| l.strip_prefix("# souls-boot-activity "))
        .filter_map(|l| l.split_whitespace().nth(1))
        .collect();
    let (kept, today) = (lines(kept), lines(&built.kinds_text));
    let mut renames = BTreeMap::new();
    let mut taken = Vec::new();
    let mut replacing = Vec::new();
    let mut added = String::new();
    for pin in &missing {
        let Some((line, kind)) = kept.get(pin.as_str()) else {
            let of_name = |k: &&Name| plain(k.as_str()) == plain(pin.as_str());
            let made: Vec<&Name> = (built.activities.iter().map(|a| &a.name))
                .filter(of_name)
                .collect();
            if played.contains(pin.as_str())
                && missing.iter().copied().filter(of_name).count() == 1
                && let [ours] = made.as_slice()
                && !header.kinds.contains(ours)
                && let Some(now) = built.rules.kinds.get(ours.as_str()).cloned()
            {
                renames.insert(ours.as_str().to_owned(), pin.as_str().to_owned());
                built.rules.kinds.insert(pin.as_str().to_owned(), now);
                taken.push((*pin).clone());
            }
            continue;
        };
        // This build's other revisions of the pin's plain name, the header pinning none of them.
        let ours: Vec<&String> = today
            .keys()
            .filter(|k| {
                plain(k) == plain(pin.as_str())
                    && !header.kinds.iter().any(|h| h.as_str() == k.as_str())
            })
            .collect();
        // Paired only one to one and owned alike: a header that misses two revisions of one name (Eden pins two of
        // `eden:hall`) never has both read as this build's one, nor a kept kind of one owner as a kind of another.
        let alone = missing
            .iter()
            .filter(|m| plain(m.as_str()) == plain(pin.as_str()))
            .count()
            == 1;
        if alone
            && let [ours] = ours.as_slice()
            && let Some(now) = built.rules.kinds.get(ours.as_str()).cloned()
            && now.owner == kind.owner
        {
            built.rules.kinds.insert(pin.as_str().to_owned(), now);
            added.push_str(&format!(
                "{KEPT_LINE}{line}\n# souls-kind-taken {} {ours}\n",
                pin.as_str()
            ));
            taken.push((*pin).clone());
            continue;
        }
        // Not paired: the kept reading, served in place of this build's lines of the name. A `# souls-boot-body` line
        // may then still name this build's ground revision, whose line is left out here.
        let mut kind = kind.clone();
        for (made, (_, read)) in today
            .iter()
            .filter(|(k, _)| plain(k) == plain(pin.as_str()))
        {
            if let Some(now) = built.rules.kinds.get(made) {
                // A floor is not of that name but of every kind of things: it is let in below, if this is one.
                let added = now.children.difference(&read.children);
                kind.children
                    .extend(added.filter(|c| *c != import_eden::FLOOR).cloned());
            }
        }
        built.rules.kinds.insert(pin.as_str().to_owned(), kind);
        replica::world_model::things_admit(&mut built.rules.kinds, import_eden::FLOOR);
        added.push_str(line);
        added.push('\n');
        replacing.push((*pin).clone());
        taken.push((*pin).clone());
    }
    let replaced = |l: &str| {
        parse_kinds(l)
            .ok()
            .and_then(|k| k.into_keys().next())
            .is_some_and(|name| {
                !header.kinds.iter().any(|k| k.as_str() == name)
                    && replacing.iter().any(|t| plain(t.as_str()) == plain(&name))
            })
    };
    let mut text: String = built
        .kinds_text
        .lines()
        .filter(|l| !replaced(l))
        .map(|l| format!("{l}\n"))
        .collect();
    text.push_str(&added);
    built.kinds_text = text;
    renamed(built, &renames);
    taken
}

/// A fork's support as its start reads it (#6802). Its `boot` is written once, at the fork, and never again, and so is
/// its header; the release's move may add entries beside the ones `boot` names, and change one of those whose kind
/// keeps its hash (`entries_upgrade`, #10234). The start checks:
///
/// - every entry file `boot` names is in `entries/` with the hash `boot` gives, or one a release wrote there
///   ([`worldd::boot::Changes`]), and the facts, moves, entry point and
///   body catalogue hash as `boot` gives, under the world's own header's kinds (which `boot` pins too);
/// - each kind the world's header pins is, by its exact pin, among the kinds this build makes (`built`: from its code,
///   the facts and `entries/`);
/// - every other file in `entries/` is a `souls-entry/1` entry of a kind the header pins by no revision, nor its
///   activity (`<kind>_activity`): a kind added since, which this start defines in the world's history
///   ([`adopt`] leaves it new, [`added_kinds`] defines it).
///
/// Anything else is refused `served-fork-support-mismatch`, with what differs: a pinned entry changed otherwise or gone, the
/// header or `boot` changed, an extra file that is not an added kind's entry.
pub(super) fn fork_support(dir: &Path, header: &Header, built: &[Name]) -> R<()> {
    let refused = |why: String| format!("served-fork-support-mismatch: {why}");
    let named = worldd::boot::fits(dir, &header.kinds).map_err(refused)?;
    if let Some(k) = header.kinds.iter().find(|k| !built.contains(k)) {
        return Err(refused(format!(
            "the world's header pins {}, which this build does not make nor the fork's {KEPT_KINDS} keep",
            k.as_str()
        )));
    }
    let pinned = |kind: &str| {
        header.kinds.iter().any(|k| {
            let p = plain(k.as_str());
            p == kind || p.strip_suffix("_activity") == Some(kind)
        })
    };
    if dir.join("entries").is_dir() {
        for e in std::fs::read_dir(dir.join("entries")).map_err(io(dir))? {
            let path = e.map_err(io(dir))?.path();
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or_default()
                .to_owned();
            if named.contains(&name) {
                continue;
            }
            let entry = std::fs::symlink_metadata(&path)
                .ok()
                .filter(|m| m.is_file() && path.extension().is_some_and(|x| x == "json"))
                .and_then(|_| std::fs::read_to_string(&path).ok())
                .and_then(|t| json::parse(&t).ok())
                .filter(|v| v.get("format").and_then(Json::str) == Some("souls-entry/1"));
            match entry
                .as_ref()
                .and_then(|v| v.get("kind"))
                .and_then(Json::str)
            {
                None => return Err(refused(format!("entries/{name} is not an entry"))),
                Some(kind) if pinned(kind) => {
                    return Err(refused(format!(
                        "entries/{name}: the world's header pins {kind} already"
                    )));
                }
                Some(_) => {}
            }
        }
    }
    Ok(())
}

/// Checks a trusted public template's support against this build, including its authoritative sealed header. Returns
/// its pins and this build's kinds text, which makes each by that pin: the fork keeps it ([`KEPT_KINDS`], #7715).
pub(crate) fn template_pins(dir: &Path) -> R<(Vec<Name>, String)> {
    let facts = std::fs::read_to_string(dir.join("facts.json")).map_err(io(dir))?;
    let mut kinds = Vec::new();
    if dir.join("entries").is_dir() {
        entries(&dir.join("entries"), &mut kinds)?;
    }
    let built = build(&facts, &kinds)?;
    let manifest = std::fs::read(dir.join("boot")).map_err(io(dir))?;
    if manifest != public_boot(dir, &built.header)? {
        return Err(
            "template-support-mismatch: public support fingerprints or runtime pins differ".into(),
        );
    }
    let parent =
        replica::effects::Header::read(&std::fs::read(dir.join("header")).map_err(io(dir))?)
            .map_err(refusal)?;
    if parent.zone != built.header.zone || parent.kinds != built.header.kinds {
        return Err(
            "template-pins-mismatch: public boot pins differ from the sealed template".into(),
        );
    }
    Ok((parent.kinds, built.kinds_text))
}

/// The world's kinds by full name, each with its owner, by this build's rules or by `header.kinds`: those its header
/// pins, and those an earlier start defined in it. A creator's own have their records in the world and are left out.
pub(super) fn own_kinds(
    dir: &Path,
    built: &Built,
    tree: &replica::tree::Tree,
) -> Vec<(String, Option<String>)> {
    use replica::kinds::defined;
    let owners = owners(dir);
    let pins = built.header.kinds.iter().map(|k| k.as_str().to_owned());
    let earlier = defined::nodes(tree)
        .into_iter()
        .filter(|(_, full, bytes)| defined::stored(full, bytes).is_none())
        .map(|(_, full, _)| full);
    let owner = |k: &String| match built.rules.kinds.get(k) {
        Some(rules) => Some(rules.owner.to_string()),
        None => owners.get(k).cloned(),
    };
    pins.chain(earlier)
        .map(|k| (k.clone(), owner(&k)))
        .collect()
}

/// The plain kinds of the floors and rooms of the world, and of what they are in, at any depth.
pub(super) fn with_floors(tree: &replica::tree::Tree) -> std::collections::BTreeSet<String> {
    let mut out = std::collections::BTreeSet::new();
    let mut todo = vec![tree.root()];
    while let Some(h) = todo.pop() {
        todo.extend(tree.children(h).unwrap_or_default());
        let Some(n) = tree.node(h) else { continue };
        if [import_eden::FLOOR, import_eden::ROOM].contains(&plain(n.kind().as_str())) {
            let mut at = Some(n);
            while let Some(n) = at {
                out.insert(plain(n.kind().as_str()).to_owned());
                at = n.parent().and_then(|id| tree.node(tree.handle(id)?));
            }
        }
    }
    out
}

/// A world creator's principal as `world.json` and `seed --creator` write it, `<32 hex>-<counter>` (its grant is
/// `creator-<32 hex>-<counter>`, G7b).
pub(super) fn creator_of(text: &str) -> R<Id> {
    text.split_once('-')
        .and_then(|(scope, n)| {
            Id::new(
                Scope(from_hex(scope).ok()?.try_into().ok()?),
                n.parse().ok()?,
            )
        })
        .ok_or_else(|| format!("a creator is <32 hex>-<counter>, not {text}"))
}

/// The world's instance name: `<lineage hex>-<zone scope hex>-<zone counter>`, the zone being the root.
pub(super) fn instance(root: Id) -> String {
    let scope = to_hex(&root.scope().0);
    format!("{scope}-{scope}-{}", root.counter())
}

/// Every `souls-entry/1` file under `dir`, by kind.
pub(crate) fn entries(dir: &Path, out: &mut Vec<(String, Json)>) -> R<()> {
    let mut text = |p: &Path| std::fs::read_to_string(p).map(Some).map_err(io(p));
    entries_by(dir, out, &mut text)
}

/// [`entries`], each file's text as `text` reads it: none passes the file over.
pub(super) fn entries_by(
    dir: &Path,
    out: &mut Vec<(String, Json)>,
    text: &mut dyn FnMut(&Path) -> R<Option<String>>,
) -> R<()> {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(io(dir))?
        .filter_map(|e| Some(e.ok()?.path()))
        .collect();
    paths.sort();
    for p in paths {
        if p.is_dir() {
            entries_by(&p, out, text)?;
        } else if p.extension().is_some_and(|x| x == "json") {
            let Some(text) = text(&p)? else { continue };
            let Ok(v) = json::parse(&text) else { continue };
            if v.get("format").and_then(Json::str) != Some("souls-entry/1") {
                continue;
            }
            if let Some(kind) = v.get("kind").and_then(Json::str) {
                out.push((kind.to_owned(), v.clone()));
            }
        }
    }
    Ok(())
}

/// The code hatches' modules a world ships (#3713): every `.wasm` file in `dir`, in name order, each checked as
/// `replica::hatch` loads a module (refused by name, so a bad module stops the boot, not an act).
pub(super) fn hatches(dir: &Path) -> R<Vec<Vec<u8>>> {
    let mut out = Vec::new();
    if !dir.is_dir() {
        return Ok(out);
    }
    let mut paths = Vec::new();
    wasm_files(dir, &mut paths)?;
    for p in paths {
        let bytes = std::fs::read(&p).map_err(io(&p))?;
        let mut named = vec![replica::ids::SHA2_256, 32];
        named.extend(sha256(&bytes));
        replica::hatch::Loaded::load(&bytes, &named)
            .map_err(|r| format!("{}: {}: {}", p.display(), r.name, r.detail))?;
        out.push(bytes);
    }
    println!("hatches: {} modules", out.len());
    Ok(out)
}

/// Every `.wasm` file under `dir`, sorted.
pub(crate) fn wasm_files(dir: &Path, out: &mut Vec<PathBuf>) -> R<()> {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(io(dir))?
        .filter_map(|e| Some(e.ok()?.path()))
        .collect();
    paths.sort();
    for p in paths {
        if p.is_dir() {
            wasm_files(&p, out)?;
        } else if p.extension().is_some_and(|x| x == "wasm") {
            out.push(p);
        }
    }
    Ok(())
}

pub(crate) fn humanoid() -> R<Family> {
    let n = |s: &str| Name::new(s).ok_or_else(|| format!("a name: {s}"));
    let leg = |s: &str| -> R<Resource> {
        Ok(Resource {
            name: n(s)?,
            class: Class::Locomotion,
            slot: None,
        })
    };
    // Two hands, each holding in its slot of the body (B4): a form's press, take or put claims one (C2).
    let hand = |s: &str, slot: u64| -> R<Resource> {
        Ok(Resource {
            name: n(s)?,
            class: Class::Manipulator,
            slot: Some(slot),
        })
    };
    Ok(Family {
        name: n("souls:humanoid")?,
        resources: vec![
            leg("souls:leg-left")?,
            leg("souls:leg-right")?,
            hand("souls:hand-left", 1)?,
            hand("souls:hand-right", 2)?,
            // The eyes and the voice B2's humanoid has (a look claims the gaze, a cheer the voice: C23).
            Resource {
                name: n("souls:eyes")?,
                class: Class::Gaze,
                slot: None,
            },
            Resource {
                name: n("souls:voice")?,
                class: Class::Voice,
                slot: None,
            },
        ],
    })
}
