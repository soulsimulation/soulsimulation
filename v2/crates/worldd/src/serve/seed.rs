//! A new world, and a kept one read again: its arrival, its Souls and its bodies.

use super::*;

/// `worldd seed --facts <facts.json> --dir <new folder> [--entries <dir>] [--souls <n>] [--at <x m>,<z m>]`: a world
/// folder from a loader's facts file, with `n` Souls (default 1) on the open ground from (x, z) (default 0,0).
/// `--arrival <place>` names the place of the facts (by name or id) joining Souls arrive at ([`arrival`]).
pub fn seed(args: &[String]) -> i32 {
    match seed_in(args) {
        Ok(name) => {
            println!("seeded {name}");
            0
        }
        Err(e) => {
            eprintln!("worldd seed: {e}");
            1
        }
    }
}

fn seed_in(args: &[String]) -> R<String> {
    let (Some(facts), Some(dir)) = (arg(args, "--facts"), arg(args, "--dir")) else {
        return Err("usage: worldd seed --facts <facts.json> --dir <new folder> [--entries <dir>] [--souls <n>] \
                    [--at <x m>,<z m>] [--arrival <place>] [--creator <32 hex>-<n>] [--stock <stock.json>]"
            .into());
    };
    let dir = PathBuf::from(dir);
    if dir.join("log").exists() {
        return Err(format!("world-exists: {} has a log", dir.display()));
    }
    let souls: u64 = arg(args, "--souls").map_or(Ok(1), |n| n.parse().map_err(|_| "--souls"))?;
    let catalogue_text = arg(args, "--bodies")
        .map(|p| std::fs::read_to_string(p).map_err(io(Path::new(p))))
        .transpose()?;
    let catalogue = catalogue_text
        .as_ref()
        .map(|text| skills::wear::Catalogue::read(text))
        .transpose()?
        .unwrap_or_default();
    let body = arg(args, "--body")
        .map(|name| {
            catalogue
                .find(name)
                .map(|p| format!(r#", "{}""#, skills::wear::hex(&p.hash)))
                .ok_or("body-unknown")
        })
        .transpose()?
        .unwrap_or_default();
    let (x, z) = match arg(args, "--at") {
        Some(at) => at
            .split_once(',')
            .and_then(|(x, z)| Some((x.trim().parse::<f64>().ok()?, z.trim().parse::<f64>().ok()?)))
            .ok_or("--at <x m>,<z m>")?,
        None => (0.0, 0.0),
    };
    let text = std::fs::read_to_string(facts).map_err(io(Path::new(facts)))?;
    let mut found = Vec::new();
    if let Some(e) = arg(args, "--entries") {
        entries(Path::new(e), &mut found)?;
    }
    // C13's stand-point repair first: the header is built from the entries the folder keeps, the ones `serve` builds
    // its rules from at each start. Built before the repair, an activity's stands (G3) differed from its rules (0.132.1).
    if arg(args, "--entries").is_some() {
        for line in import_eden::clear_stand_points(&import_eden::load(&text)?, &mut found) {
            println!("stand point: {line}");
        }
    }
    // The world's stock and its libraries (#4837), kept in its folder: every start reads them.
    let stock = arg(args, "--stock")
        .map(|p| worldd::stock::Data::load(Path::new(p)))
        .transpose()?;
    let mut built = build_stocked(&text, &found, stock.as_ref(), true)?;
    // The place Souls arrive at (`--arrival`), checked against the facts now: a seed never names one they lack.
    let arrival_field = match arg(args, "--arrival") {
        Some(place) => {
            arrival_of(&json::parse(&text)?, place)?;
            format!(", \"arrival\": {}", Json::Str(place.clone()).to_json())
        }
        None => String::new(),
    };
    std::fs::create_dir_all(dir.join("entries")).map_err(io(&dir))?;
    std::fs::write(dir.join("facts.json"), &text).map_err(io(&dir))?;
    if let Some(stock) = &stock {
        stock.keep(&dir)?;
        println!(
            "stock: {} containers stocked, {} placed copies carry a row",
            built.stock.stocks.len(),
            built.stock.placed.len()
        );
    }
    if let Some(text) = catalogue_text {
        std::fs::write(dir.join("bodies.json"), text).map_err(io(&dir))?;
    }
    if arg(args, "--entries").is_some() {
        for (kind, v) in &found {
            let p = dir
                .join("entries")
                .join(format!("{}.json", kind.replace(':', ".")));
            std::fs::write(&p, v.to_json()).map_err(io(&p))?;
        }
        println!("entries: {}", found.len());
        // The code hatches' modules shipped beside the entries (#3713), each kept under the hash it is named by.
        let mut modules = Vec::new();
        if let Some(e) = arg(args, "--entries") {
            wasm_files(Path::new(e), &mut modules)?;
        }
        if !modules.is_empty() {
            std::fs::create_dir_all(dir.join("hatches")).map_err(io(&dir))?;
        }
        for m in &modules {
            let bytes = std::fs::read(m).map_err(io(m))?;
            let p = dir
                .join("hatches")
                .join(format!("1220{}.wasm", to_hex(&sha256(&bytes))));
            std::fs::write(&p, &bytes).map_err(io(&p))?;
        }
        println!("hatches: {}", modules.len());
        // The facts' courses kept for this build (S12), from the entries as `serve` reads them back: its first start
        // reads them instead of cutting the punts' town again.
        let mut kept = Vec::new();
        entries(&dir.join("entries"), &mut kept)?;
        courses_cached(Some(&dir.join("facts.courses")), &text, &kept)?;
    }
    // The Souls: ids of a scope of their own (not the tree's minter's), a token each.
    let name = instance(built.root);
    let mut scope = [0u8; 16];
    scope.copy_from_slice(&sha256(format!("souls/worldd-seed/souls/{name}").as_bytes())[..16]);
    let (mut rows, mut hashes, mut secrets) = (Vec::new(), String::new(), String::new());
    let mut urandom = std::fs::File::open("/dev/urandom").map_err(|e| e.to_string())?;
    for k in 0..souls {
        let counter = k + 1;
        let (xm, zm) = (
            (x * 1000.0) as i64 + k as i64 * APART_MM,
            (z * 1000.0) as i64,
        );
        rows.push(format!("[{counter}, {xm}, {zm}{body}]"));
        let mut secret = [0u8; 32];
        std::io::Read::read_exact(&mut urandom, &mut secret).map_err(|e| e.to_string())?;
        let grant = format!("soul-{}-{counter}", to_hex(&scope));
        let token = format!("{grant}.{}", to_hex(&secret));
        hashes.push_str(&format!("{grant} {}\n", to_hex(&sha256(token.as_bytes()))));
        secrets.push_str(&token);
        secrets.push('\n');
    }
    std::fs::write(dir.join("tokens"), hashes).map_err(io(&dir))?;
    let secret_path = dir.join("souls.tokens");
    std::fs::write(&secret_path, secrets).map_err(io(&secret_path))?;
    std::fs::set_permissions(&secret_path, std::fs::Permissions::from_mode(0o600))
        .map_err(io(&secret_path))?;
    // The log, its first record the import's part, and a large ground's other tiles in the next: the world from empty.
    let (mut log, _) =
        Log::open(FileStore::open(&dir.join("log")).map_err(refusal)?, EPOCH).map_err(refusal)?;
    let mut n = 0;
    let (header, parts) =
        worldd::seed_parts::of(&built.header, &std::mem::take(&mut built.part)).map_err(refusal)?;
    built.header = header;
    for part in parts {
        n = log.append(part).map_err(refusal)?;
    }
    log.wait_durable(n + 1).map_err(refusal)?;
    drop(log.close());
    // Its header, the one the part names (K16): every start serves the world under it.
    keep_header(&dir, &built, &built.header)?;
    // The world's one creator (G7b), if named: `serve` takes its edits.
    let creator = match arg(args, "--creator") {
        Some(c) => format!(", \"creator\": \"{c}\"", c = creator_of(c).map(|_| c)?),
        None => String::new(),
    };
    let meta = format!(
        "{{\"format\": \"souls/world/1\", \"name\": \"{name}\", \"souls_scope\": \"{}\", \"souls\": [{}], \
         \"entry\": [{}, {}]{creator}{arrival_field}}}\n",
        to_hex(&scope),
        rows.join(", "),
        (x * 1000.0) as i64,
        (z * 1000.0) as i64
    );
    std::fs::write(dir.join("world.json"), meta).map_err(io(&dir))?;
    if souls == 0 {
        std::fs::write(
            dir.join("entry.json"),
            format!("[{}, {}]", (x * 1000.0) as i64, (z * 1000.0) as i64),
        )
        .map_err(io(&dir))?;
        std::fs::write(dir.join("boot"), public_boot(&dir, &built.header)?).map_err(io(&dir))?;
    }
    Ok(name)
}

/// The point Souls arrive at in a world whose `world.json` names an `arrival` place (a place of its facts, by its
/// `name` or its `id`): the middle of that place's outline (or line), mm. None when the world names none, and the
/// world's `entry` stands. A named place the facts do not hold is refused by name (`seed` and `worldd arrival` refuse
/// it; a start says so and births at the entry).
pub(super) fn arrival(meta: &Json, facts: &str) -> R<Option<(i64, i64)>> {
    let Some(name) = meta.get("arrival") else {
        return Ok(None);
    };
    let name = name.str().ok_or("world.json: arrival is a place's name")?;
    arrival_of(&json::parse(facts)?, name).map(Some)
}

/// The middle of the outline (or line) of the place `name` (its `name` or `id`) in `facts`, mm.
pub(super) fn arrival_of(facts: &Json, name: &str) -> R<(i64, i64)> {
    let place = facts
        .get("places")
        .and_then(Json::arr)
        .unwrap_or(&[])
        .iter()
        .find(|p| {
            p.get("name").and_then(Json::str) == Some(name)
                || p.get("id").and_then(Json::str) == Some(name)
        })
        .ok_or_else(|| format!("arrival-unknown: the facts name no place {name:?}"))?;
    let points: Vec<(i64, i64)> = place
        .get("polygon")
        .or_else(|| place.get("line"))
        .and_then(Json::arr)
        .unwrap_or(&[])
        .iter()
        .filter_map(|p| match p.arr()? {
            [Json::Int(x), Json::Int(z), ..] => {
                Some((i64::try_from(*x).ok()?, i64::try_from(*z).ok()?))
            }
            _ => None,
        })
        .collect();
    let (Some(x0), Some(x1), Some(z0), Some(z1)) = (
        points.iter().map(|p| p.0).min(),
        points.iter().map(|p| p.0).max(),
        points.iter().map(|p| p.1).min(),
        points.iter().map(|p| p.1).max(),
    ) else {
        return Err(format!("arrival-unknown: place {name:?} has no outline"));
    };
    Ok(((x0 + x1) / 2, (z0 + z1) / 2))
}

/// `worldd arrival --dir <world folder> --place <place>`: the world's Souls arrive at `<place>` (a place of its facts, by
/// name or id) from its next start: `world.json`'s `arrival` set, the place checked against its facts first. Prints
/// the point, metres. `--clear` removes it, and Souls arrive at the world's `entry` again.
pub fn set_arrival(args: &[String]) -> i32 {
    match set_arrival_in(args) {
        Ok(line) => {
            println!("{line}");
            0
        }
        Err(e) => {
            eprintln!("worldd arrival: {e}");
            1
        }
    }
}

/// What `worldd arrival` says of the creator's own arrival (#5006): this file's is overridden while the creator names one.
const CREATOR_FIRST: &str = "; while the world's creator names a place (`souls-god arrival`), Souls arrive there \
                             instead, and the world's start says so";

fn set_arrival_in(args: &[String]) -> R<String> {
    let usage = "usage: worldd arrival --dir <world folder> (--place <place> | --clear)";
    let dir = PathBuf::from(arg(args, "--dir").ok_or(usage)?);
    let place = arg(args, "--place").cloned();
    let clear = args.iter().any(|a| a == "--clear");
    if place.is_some() == clear {
        return Err(usage.into());
    }
    let meta_path = dir.join("world.json");
    let parsed = json::parse(&std::fs::read_to_string(&meta_path).map_err(io(&meta_path))?)?;
    let Json::Obj(mut meta) = parsed else {
        return Err("world.json is not souls/world/1".into());
    };
    if !meta
        .iter()
        .any(|(k, v)| k == "format" && v.str() == Some("souls/world/1"))
    {
        return Err("world.json is not souls/world/1".into());
    }
    meta.retain(|(k, _)| k != "arrival");
    let line = match place {
        Some(place) => {
            let facts = dir.join("facts.json");
            let (x, z) = arrival_of(
                &json::parse(&std::fs::read_to_string(&facts).map_err(io(&facts))?)?,
                &place,
            )?;
            let line = format!(
                "arrival: {place} at {:.3},{:.3} m, from the next start{CREATOR_FIRST}",
                x as f64 / 1000.0,
                z as f64 / 1000.0
            );
            meta.push(("arrival".into(), Json::Str(place)));
            line
        }
        None => format!(
            "arrival: cleared; Souls arrive at the entry from the next start{CREATOR_FIRST}"
        ),
    };
    view_out::write_whole(
        &meta_path,
        format!("{}\n", Json::Obj(meta).to_json()).as_bytes(),
    )
    .map_err(refusal)?;
    Ok(line)
}

/// The Souls `world.json` names: (body, x mm, z mm).
pub(super) fn souls(meta: &Json) -> R<Vec<(Id, i64, i64)>> {
    let scope: [u8; 16] = meta
        .get("souls_scope")
        .and_then(Json::str)
        .and_then(|h| from_hex(h).ok()?.try_into().ok())
        .ok_or("world.json: souls_scope")?;
    let int = |v: &Json| match v {
        Json::Int(n) => i64::try_from(*n).ok(),
        _ => None,
    };
    meta.get("souls")
        .and_then(Json::arr)
        .unwrap_or(&[])
        .iter()
        .map(|row| {
            let r = row.arr().unwrap_or(&[]);
            match (
                r.first().and_then(int),
                r.get(1).and_then(int),
                r.get(2).and_then(int),
            ) {
                (Some(c), Some(x), Some(z)) => Ok((
                    Id::new(Scope(scope), c as u64).ok_or("world.json: a soul's counter")?,
                    x,
                    z,
                )),
                _ => Err("world.json: a soul is [counter, x mm, z mm]".to_owned()),
            }
        })
        .collect()
}

/// Original B15 birth choice reader: only admitted exact hashes enter the canonical body.
pub(super) fn born(
    meta: &Json,
    catalogue: &skills::wear::Catalogue,
) -> R<std::collections::BTreeMap<Id, [u8; 32]>> {
    let ids = souls(meta)?;
    let rows = meta.get("souls").and_then(Json::arr).unwrap_or(&[]);
    let mut out = std::collections::BTreeMap::new();
    for ((id, _, _), row) in ids.iter().zip(rows) {
        if let Some(value) = row.arr().and_then(|r| r.get(3)) {
            let preset = value
                .str()
                .and_then(|s| catalogue.find(s))
                .ok_or("body-unknown")?;
            out.insert(*id, preset.hash);
        }
    }
    Ok(out)
}

/// Fixed private migration support. It can choose only an already admitted birth, never mutate a live body. A row
/// with no body may carry `look`, a humanoid look's params as JSON text (#3998's, at most `skills::wear::LOOK_MOST`
/// bytes, one object): the body is born wearing it, as if its Soul's first act had been `life:look` (old Eden's
/// residents, each made in today's editor).
pub(super) fn imported_births(
    dir: &Path,
    header: &replica::effects::Header,
    catalogue: &skills::wear::Catalogue,
    born: &mut BTreeMap<Id, [u8; 32]>,
    looks: &mut BTreeMap<Id, Vec<u8>>,
) -> R<()> {
    let path = dir.join("births.json");
    let metadata = match std::fs::symlink_metadata(&path) {
        Ok(metadata) => metadata,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(_) => return Err("body-births-unavailable".into()),
    };
    let bad = "body-births-invalid";
    if !metadata.is_file() || metadata.len() > 4 * 1024 * 1024 {
        return Err(bad.into());
    }
    let bytes = std::fs::read(&path).map_err(|_| bad)?;
    let value = json::parse(std::str::from_utf8(&bytes).map_err(|_| bad)?)?;
    let fields = value.obj().ok_or(bad)?;
    if fields.len() != 6
        || fields.iter().any(|(k, _)| {
            ![
                "format",
                "world",
                "lineage",
                "zone",
                "catalogueHash",
                "births",
            ]
            .contains(&k.as_str())
        })
    {
        return Err(bad.into());
    }
    if value.get("format").and_then(Json::str) != Some("souls-births/1")
        || value
            .get("world")
            .and_then(Json::str)
            .is_none_or(str::is_empty)
        || value.get("lineage").and_then(Json::str) != Some(to_hex(&header.lineage.0).as_str())
        || value.get("zone").and_then(Json::str)
            != Some(directoryd::accounts::principal_text(header.zone).as_str())
    {
        return Err("body-births-world".into());
    }
    let source = dir.join("bodies.json");
    let metadata = std::fs::symlink_metadata(&source).map_err(|_| bad)?;
    if !metadata.is_file() || metadata.len() > 4 * 1024 * 1024 {
        return Err(bad.into());
    }
    let source = std::fs::read(&source).map_err(|_| bad)?;
    if value.get("catalogueHash").and_then(Json::str) != Some(to_hex(&sha256(&source)).as_str()) {
        return Err("body-births-catalogue".into());
    }
    let rows = value.get("births").and_then(Json::arr).ok_or(bad)?;
    if rows.len() > 65_536 {
        return Err(bad.into());
    }
    let mut seen = BTreeMap::new();
    let mut new_looks = BTreeMap::new();
    for row in rows {
        let fields = row.obj().ok_or(bad)?;
        if !(3..=4).contains(&fields.len())
            || fields
                .iter()
                .any(|(k, _)| !["soul", "entry", "asked", "body", "look"].contains(&k.as_str()))
        {
            return Err(bad.into());
        }
        let soul = row
            .get("soul")
            .and_then(Json::str)
            .and_then(directoryd::accounts::principal_from_text)
            .ok_or(bad)?;
        if row.get("entry").and_then(Json::str) != value.get("zone").and_then(Json::str)
            || row.get("asked") != Some(&Json::Int(0))
        {
            return Err(bad.into());
        }
        let choice = match row.get("body") {
            None => None,
            Some(Json::Str(text)) => Some(
                catalogue
                    .find(text)
                    .filter(|p| skills::wear::hex(&p.hash) == *text)
                    .ok_or("body-births-unknown")?
                    .hash,
            ),
            Some(_) => return Err("body-births-unknown".into()),
        };
        let look = match row.get("look") {
            None => None,
            Some(Json::Str(text))
                if choice.is_none()
                    && text.len() <= skills::wear::LOOK_MOST
                    && json::parse(text).is_ok_and(|v| v.obj().is_some()) =>
            {
                Some(text.as_bytes().to_vec())
            }
            Some(_) => return Err("body-births-look".into()),
        };
        if let Some(look) = look {
            new_looks.insert(soul, look);
        }
        if seen.insert(soul, choice).is_some() {
            return Err("body-births-duplicate".into());
        }
        if let Some(held) = born.get(&soul)
            && Some(*held) != choice
        {
            return Err("body-births-contradictory".into());
        }
    }
    for (soul, hash) in seen {
        if let Some(hash) = hash {
            born.insert(soul, hash);
        }
    }
    looks.extend(new_looks);
    Ok(())
}

/// The world's bodies: none on a first start (each Soul's is born when it first acts, C3); on a restart, each body
/// where the log last had it. The planner keeps its own town and all declared seats are registered. `entry` is where
/// the world's Souls are born on its ground: a restart's last resort for a body it cannot place on its own ground.
#[allow(clippy::too_many_arguments)]
pub(crate) fn bodies(
    town: Town,
    planner: Town,
    ground: Id,
    entry: Vec3,
    placed: &Placed,
    places: Vec<PlaceAt>,
    runs: Vec<(Id, sim::courses::rides::SeatRun)>,
    builds: &std::collections::BTreeMap<Id, replica::kinds::sizes::Build>,
) -> Result<Bodies, Refusal> {
    let family = humanoid().map_err(|e| Refusal {
        name: "family",
        detail: e,
    })?;
    // Each recorded body is placed on its own, so one never stops the others starting (a local failure never stops
    // unrelated actors), and always at a point it may stand on: where the log had it; off its floor, by the restart
    // rule (`Bodies::add_body_at_built`, E11d); a body that cannot be placed on its own ground at all (its floor or seat
    // gone) at the world's entry (`Bodies::add_body_at_entry`), named. Only a body with no recorded build is left out.
    let mut at = Vec::new();
    let mut lost = Vec::new();
    for (id, (pose, _)) in placed {
        match recorded_body(&town, &places, *id, pose, builds) {
            Ok(one) => at.push(one),
            Err(r) => {
                eprintln!(
                    "worldd: {} cannot be placed where the log had it: {}",
                    replica::world_model::show(*id),
                    refusal(r)
                );
                lost.push((*id, *pose));
            }
        }
    }
    // The things on a course (today's punts, #3603): their seats are boarded and left only at their home stop.
    let mut moving = Vec::new();
    if let Some(gh) = town.tree.handle(ground) {
        for &c in town.tree.children(gh).unwrap_or(&[]) {
            if let Some(n) = town.tree.node(c)
                && let Some(course) = n
                    .fields()
                    .get(&replica::schedule::F_COURSE)
                    .and_then(replica::schedule::course::Course::read)
            {
                moving.push((n.id(), course));
            }
        }
    }
    let owns: Vec<(Id, sim::slots::Footprint)> = places
        .iter()
        .map(|p| (p.thing, p.floor))
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .map(|(thing, floor)| (thing, worldd::places::footprint(&town.tree, thing, floor)))
        .collect();
    let mut b = Bodies::with_planner(town, planner, 50_000)?;
    for s in places {
        b.add_place(s)?;
    }
    for (thing, own) in owns {
        b.slots.footprint(thing, own);
    }
    for (thing, course) in moving {
        let home = course.stations.first().map_or(Vec3::ZERO, |s| s.at);
        b.slots.moving(thing, &course, home)?;
    }
    // The seats that move with their cabins (N14): boarded and left only where they stand at a stop.
    for (thing, r) in runs {
        b.slots.trip_ends(thing, r.ends.clone());
        if let Err(e) = b.slots.run(thing, r.slot, &r.course, r.stops) {
            eprintln!("worldd: a ride's slot run did not load: {}", refusal(e));
        }
    }

    for (a, build) in at {
        let id = a.id;
        if let Err(r) = b.add_body_at_built(family.clone(), a, placed, build) {
            eprintln!(
                "worldd: {} cannot be added where the log had it: {}",
                replica::world_model::show(id),
                refusal(r)
            );
            if let Some((pose, _)) = placed.get(&id) {
                lost.push((id, *pose));
            }
        }
    }
    for (id, pose) in lost {
        let placed_at = match builds.get(&id) {
            Some(&build) => b.add_body_at_entry(family.clone(), id, build, entry, &pose),
            None => Err(Refusal {
                name: "body-unknown",
                detail: "recorded build missing".into(),
            }),
        };
        match placed_at {
            Ok(()) => eprintln!(
                "worldd: {} placed at the world's entry (resume-entry)",
                replica::world_model::show(id)
            ),
            Err(r) => eprintln!(
                "worldd: {} was not placed again, left out: {}",
                replica::world_model::show(id),
                refusal(r)
            ),
        }
    }
    Ok(b)
}

/// One recorded body placed again for [`bodies`]: on its recorded ground, or by its seat's stand point when it sat,
/// with its build. A body killed off its floor (mid-climb out of a seat, E11d) is placed where it was
/// (`sim::slots::placed_off`); `Bodies::add_body_at_built` resumes it.
fn recorded_body(
    town: &Town,
    places: &[PlaceAt],
    id: Id,
    pose: &replica::pose::Pose,
    builds: &std::collections::BTreeMap<Id, replica::kinds::sizes::Build>,
) -> Result<(sim::mover::Body, replica::kinds::sizes::Build), Refusal> {
    let build = builds.get(&id).copied().ok_or_else(|| Refusal {
        name: "body-unknown",
        detail: "recorded build missing".into(),
    })?;
    let (node, point, facing) = match pose.support {
        replica::pose::Support::Surface { surface, .. } => {
            (surface, pose.position, pose.orientation)
        }
        replica::pose::Support::Slot => {
            let site = places
                .iter()
                .find(|p| {
                    p.thing == pose.frame.node && pose.frame.slot.is_none_or(|s| s == p.place.slot)
                })
                .ok_or_else(|| Refusal {
                    name: "place-unknown",
                    detail: "recorded support unavailable".into(),
                })?;
            (site.floor, site.stand()?, site.facing)
        }
        replica::pose::Support::Volume { .. }
        | replica::pose::Support::Track
        | replica::pose::Support::None => {
            return Err(Refusal {
                name: "recorded-body-support",
                detail: "unsupported native body support".into(),
            });
        }
    };
    let surfaces = town.surfaces_for(build.size).ok_or_else(|| Refusal {
        name: "body-class-unprepared",
        detail: "recorded body".into(),
    })?;
    let surface = surfaces.get(&node).ok_or_else(|| Refusal {
        name: "no-surface",
        detail: "recorded ground".into(),
    })?;
    let frame = Frame { node, slot: None };
    // A body that sat stands at its seat's stand point until its seat is held again, or for good when the seat is gone
    // or taken: at a point it may stand on.
    let moved = if pose.support == replica::pose::Support::Slot {
        worldd::bodies::legal_near(town, surface, id, frame, point, facing, build)?
    } else {
        sim::slots::placed_off(surface, id, frame, point, facing, build)?
    };
    Ok((moved, build))
}

/// The world's store; its reads at the start are made [`patiently`] (#1960), and its own objects are under the store
/// generation its folder names (#4954, [`placed`]).
pub(super) type Bucket = Shared<Patient<Generation<supervisor::bucket::Bucket>>>;

/// The world by its name, and the store generation its folder names (`generation`, #4954): a rebuilt world's own
/// objects are under `g/<label>/` in the store, so it starts on an empty place and nothing of the old world's moves. A
/// `generation` file that cannot be read refuses the start: a world never ships to a place it did not name.
pub(super) fn placed(name: &str, dir: &Path) -> R<(supervisor::World, Option<String>)> {
    Ok((
        supervisor::World::parse(name)?,
        supervisor::generation(dir)?,
    ))
}
