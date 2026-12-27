//! A world's own rules with code (#10895): an add-on is a code hatch's module ([`replica::hatch`]) in the world's folder,
//! which answers one question of the core for that world. One question is open, what weather a day has
//! ([`sim::daylight::Rule`]).
//!
//! - **Off unless a host sets one**, for one world at a time: `worldd addon` ([`run`]) checks the module, keeps it as
//!   `<world>/addons/1220<hash>.wasm` and writes the wish into `world.json`, from the next start. That start's first tick
//!   writes the world's root ([`replica::addons::F_ADDONS`]), which says what holds from then on.
//! - **A copy leaves it off** (#11040). A rule runs only while this world's own `world.json` asks for it. A fork's asks for
//!   none, so the rule its root brought along is not run, whether or not its file lies in the folder: the root is set back
//!   to none, and the host is told what was left off and how to add it. Nobody's code starts by itself in another's world.
//! - **Only where the server is started for it** (`worldd serve --addons`, as `v2/tools/dev/run.sh` does). The servers of
//!   other people's worlds are never started so: without the word no file here is opened, whatever a folder brings along,
//!   and a root that names a rule is set back to none.
//! - **It cannot stop its world.** The interpreter gives a rule nothing but the day it is asked for, limits its memory and
//!   counts its steps. Whatever goes wrong with one, its file missing among it, is a day of the core's own weather, and the
//!   host is told since when and why (`addons` in `health.json`, `worldd addon --state`).

use std::io::Read;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};

use replica::addons::Named;
use replica::effects::Refusal;
use replica::encode::{Name, from_hex, to_hex};
use replica::hatch::Loaded;
use replica::ids::{SHA2_256, sha256};
use replica::rules::json::{self, Value as Json};
use replica::sky::{self, Calendar, DAY_US};
use replica::time::Micros;
use replica::tree::Tree;
use sim::daylight::{self, Asked, Rule, SLOTS};

// A rule's panic is caught ([`guarded`]), which a program built to abort on one can't do (`panic` in v2/Cargo.toml).
#[cfg(not(panic = "unwind"))]
compile_error!("worldd is built with panic = \"unwind\"");

type R<T> = Result<T, String>;

/// `world.json`'s key, and `health.json`'s.
const KEY: &str = "addons";
/// The one question open, as both files name it.
const WEATHER: &str = "weather";
/// The folder of a world's modules, in its own.
pub const FOLDER: &str = "addons";
/// The most bytes a module's file may have: read no further.
const FILE_MOST: u64 = 1 << 20;
/// The most bytes a `days.json` may have, about a thousand days: read no further.
const DAYS_MOST: u64 = 64 << 10;
/// The most characters of a refusal that are told.
const SAID_MOST: usize = 400;
/// The seed of the world a rule is tried for.
pub const SEED_TRIED: u64 = 1;
/// The most steps a rule may take for one day.
const STEPS_MOST: u64 = 100_000;
/// How old `health.json` may be, in seconds, for a world that runs: it is written every [`crate::measures::EVERY`].
const FRESH_S: u64 = 30;

/// What a start is told of its world's rules: the folder of the world, and what `world.json` wishes ([`wished`]).
pub struct Start {
    pub dir: PathBuf,
    pub asked: Option<Option<Named>>,
}

/// A start's rule, opened before its clock runs.
pub struct Opened {
    /// The rule the root names, for the weather up to this start's first tick and, when no other is asked for, after it.
    pub held: Option<Rule>,
    /// What to tell of it, when it stays.
    pub on: Option<On>,
    /// What this start sets in its place, or none for the core's own weather.
    pub next: Option<Option<(Named, Rule)>>,
}

fn why(r: Refusal) -> String {
    if r.detail.is_empty() {
        r.name.to_owned()
    } else {
        format!("{}: {}", r.name, r.detail)
    }
}

/// The weather's rule `world.json` wishes for: none when it says nothing of one (the root's word stands), `Some(None)`
/// for the core's own weather, an error when what it says does not read.
pub fn wished(meta: &Json) -> R<Option<Option<Named>>> {
    let Some(v) = meta.get(KEY).and_then(|a| a.get(WEATHER)) else {
        return Ok(None);
    };
    if v.str() == Some("none") {
        return Ok(Some(None));
    }
    let text = |k: &str| v.get(k).and_then(Json::str);
    let named = text("name")
        .and_then(called)
        .zip(text("module").and_then(|m| from_hex(m).ok()));
    let (name, module) =
        named.ok_or("world.json: addons.weather is \"none\" or a rule's name and module")?;
    Ok(Some(Some(Named { name, module })))
}

/// `text` as a rule's name: a small letter, then small letters, digits, _ and -, at most 40 in all, which the record
/// takes behind its namespace ([`replica::addons::value`]).
fn called(text: &str) -> Option<Name> {
    let plain = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-';
    if !text.starts_with(|c: char| c.is_ascii_lowercase()) || text.len() > 40 {
        return None;
    }
    text.bytes().all(plain).then(|| Name::new(text)).flatten()
}

/// What `of` answers, its panic a failure like any other: a rule runs on the thread that steps the world.
fn guarded<T>(of: impl FnOnce() -> Result<T, Refusal>) -> R<T> {
    match catch_unwind(AssertUnwindSafe(of)) {
        Ok(said) => said.map_err(why),
        Err(_) => Err("addon-panicked: the interpreter stopped on it".to_owned()),
    }
}

/// The bytes of the file at `path`, or none when it has more than `most`: read no further.
fn read_most(path: &Path, most: u64) -> std::io::Result<Option<Vec<u8>>> {
    let mut bytes = Vec::new();
    let mut file = std::fs::File::open(path)?.take(most + 1);
    file.read_to_end(&mut bytes)?;
    Ok((bytes.len() as u64 <= most).then_some(bytes))
}

/// The bytes of the module's file at `path`, at most [`FILE_MOST`].
fn bytes_at(path: &Path) -> R<Vec<u8>> {
    let io = |e: std::io::Error| match e.kind() {
        std::io::ErrorKind::NotFound => {
            "addon-missing: the rule's file is not in this world's folder; set it again with \
             `worldd addon`"
                .to_owned()
        }
        _ => format!("addon-unread: {e}"),
    };
    let bytes = read_most(path, FILE_MOST).map_err(io)?;
    bytes.ok_or_else(|| format!("addon-too-large: more than {FILE_MOST} bytes"))
}

/// `said` on one line and in plain sight, [`SAID_MOST`] characters of it: part of it may be a stranger's, as a name in
/// their module, and a line of theirs could speak to the program that reads this one's.
fn one_line(said: &str) -> String {
    let hidden = |c: char| {
        c.is_control()
            || matches!(c, '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}')
    };
    let mut out = String::new();
    for c in said.chars().take(SAID_MOST) {
        if hidden(c) {
            out.extend(c.escape_unicode());
        } else {
            out.push(c);
        }
    }
    if said.chars().nth(SAID_MOST).is_some() {
        out.push('…');
    }
    out
}

fn file_of(dir: &Path, module: &[u8]) -> PathBuf {
    dir.join(FOLDER).join(format!("{}.wasm", to_hex(module)))
}

/// One day asked of `module`: its number, weekday, year, month, day and the world's seed, as one read of six words. It
/// answers 0 for a day it leaves to the core, or 1 with twelve words, a kind for each two hours. With the steps it took.
fn answer(module: &Loaded, asked: &Asked) -> R<(Option<[u8; SLOTS]>, u64)> {
    let [y, m, d] = asked.date;
    let seed = i64::try_from(asked.seed).unwrap_or(0);
    let words = vec![asked.day, asked.weekday, y, m, d, seed];
    let (ran, out) = guarded(|| module.run_writing(&[words], STEPS_MOST, 1))?;
    if ran.answer == 0 {
        return Ok((None, ran.steps));
    }
    let kinds: Option<Vec<u8>> = (out.first())
        .and_then(|words| words.iter().map(|w| u8::try_from(*w).ok()).collect())
        .filter(|_| ran.answer == 1);
    match kinds.map(<[u8; SLOTS]>::try_from) {
        Some(Ok(kinds)) => Ok((Some(kinds), ran.steps)),
        _ => Err(format!(
            "addon-answer-malformed: a day is 0, or 1 and {SLOTS} kinds of weather"
        )),
    }
}

/// The rule `named` in the world folder `dir`, and why it does not load, if so: such a rule fails for every day.
fn opened(dir: &Path, named: &Named) -> (Rule, R<()>) {
    let loaded = bytes_at(&file_of(dir, &named.module))
        .and_then(|bytes| guarded(|| Loaded::load(&bytes, &named.module)));
    let said = loaded.as_ref().map(|_| ()).map_err(Clone::clone);
    let rule = move |day: &Asked| match &loaded {
        Ok(module) => answer(module, day).map(|(kinds, _)| kinds),
        Err(e) => Err(e.clone()),
    };
    (Box::new(rule), said)
}

/// The rules of the world `tree` at a start: the one its root names and the one `start` asks for in its place, both read
/// from the world's folder. With no `start`, on a server that runs none, no file is opened and none is asked for; nor for a
/// world whose own `world.json` names none, a copy of the one that did.
pub fn open(start: Option<Start>, tree: &Tree, cal: Option<&Calendar>) -> Opened {
    let root = tree.node(tree.root());
    let held = match root.map_or(Ok(None), |r| replica::addons::read(r.fields())) {
        Ok(held) => held,
        Err(e) => {
            eprintln!("worldd: add-on: {e}; the core's own weather");
            None
        }
    };
    let Some(start) = start else {
        if let Some((named, _)) = &held {
            let name = named.name.as_str();
            println!(
                "worldd: add-on: this server runs none; the weather's rule {name} is set back to none"
            );
        }
        return Opened {
            held: None,
            on: None,
            next: held.is_some().then_some(None),
        };
    };
    if start.asked.is_none()
        && let Some((named, _)) = &held
    {
        tell_left_off(named);
        return Opened {
            held: None,
            on: None,
            next: Some(None),
        };
    }
    let next = (start.asked)
        .filter(|asked| asked.as_ref() != held.as_ref().map(|h| &h.0))
        .map(|asked| {
            asked.map(|named| {
                let (rule, _) = opened(&start.dir, &named);
                (named, rule)
            })
        });
    let (rule, on) = match held {
        Some((named, since)) => {
            let (rule, loads) = opened(&start.dir, &named);
            let mut on = On::new(named, since, cal);
            if next.is_none() {
                on.tell(None, loads.as_ref().err().map(String::as_str));
            }
            (Some(rule), next.is_none().then_some(on))
        }
        None => (None, None),
    };
    Opened {
        held: rule,
        on,
        next,
    }
}

/// `health.json`'s word for a rule that was left off: of the world this one was copied from.
const LEFT_OFF: &str = "left_off";

/// How the host adds the rule `name` that a copy left off.
fn adds(name: &str) -> String {
    format!(
        "`worldd addon --dir <this world's folder> --weather {name}.wasm` adds it from the next start, with the file from \
         whoever made that world"
    )
}

/// Tells the host of a copy that `named`, which the world it is a copy of goes by, does not run here ([`On::tell`]).
fn tell_left_off(named: &Named) {
    let name = named.name.as_str();
    println!(
        "worldd: add-on: the weather's rule {name} of the world this one was copied from is left off; {}",
        adds(name)
    );
    let said = vec![
        ("name".to_owned(), Json::s(name)),
        (LEFT_OFF.to_owned(), Json::Bool(true)),
    ];
    let all = Json::Obj(vec![(WEATHER.to_owned(), Json::Obj(said))]);
    crate::measures::ADDONS.set_json(all.to_json());
}

/// The rule a running world goes by, and what its host was last told of it.
pub struct On {
    named: Named,
    since: String,
    told: Option<Option<String>>,
}

fn date([y, m, d]: [i64; 3]) -> String {
    format!("{y:04}-{m:02}-{d:02}")
}

impl On {
    /// `named`, on since world time `since`, told as the local day of `cal`.
    pub fn new(named: Named, since: Micros, cal: Option<&Calendar>) -> On {
        let day = cal
            .and_then(|c| c.local(since).ok())
            .map(|l| l.div_euclid(DAY_US));
        On {
            named,
            since: day.map_or_else(String::new, |d| date(sky::civil_from_days(d).0)),
            told: None,
        }
    }

    /// Tells the host how the rule does: used, or skipped on local day `day` (at this start, when that is none) for
    /// `failed`. Only a change is told: a line, and `addons` in `health.json`, whose own thread writes it.
    pub fn tell(&mut self, day: Option<i64>, failed: Option<&str>) {
        let failed = failed.map(str::to_owned);
        if self.told.as_ref() == Some(&failed) {
            return;
        }
        let name = self.named.name.as_str();
        let mut said = vec![
            ("name".to_owned(), Json::s(name)),
            ("module".to_owned(), Json::s(&to_hex(&self.named.module))),
            ("on_since".to_owned(), Json::s(&self.since)),
        ];
        match &failed {
            None => println!("worldd: add-on: the weather goes by the rule {name}"),
            Some(e) => {
                let since = day.map_or_else(
                    || "this start".to_owned(),
                    |d| date(sky::civil_from_days(d).0),
                );
                eprintln!(
                    "worldd: add-on: the weather's rule {name} is skipped since {since}, because {e}; the core's own \
                     weather instead"
                );
                said.push(("skipped_since".to_owned(), Json::s(&since)));
                said.push(("because".to_owned(), Json::s(e)));
            }
        }
        let all = Json::Obj(vec![(WEATHER.to_owned(), Json::Obj(said))]);
        crate::measures::ADDONS.set_json(all.to_json());
        self.told = Some(failed);
    }
}

/// `worldd addon --dir <world folder> --weather <file.wasm>`: the world's weather goes by this rule from its next start;
/// `--clear`, by the core's own again; `--state`, how it stands now. `worldd addon --check <folder>` needs no world: it
/// says of an add-on's folder what handing it in asks first ([`check`]).
pub fn run(args: &[String]) -> i32 {
    match set(args) {
        Ok(line) => {
            println!("{line}");
            0
        }
        Err(e) => {
            eprintln!("worldd addon: {}", one_line(&e));
            1
        }
    }
}

fn set(args: &[String]) -> R<String> {
    let usage = "usage: worldd addon --dir <world folder> (--weather <file.wasm> | --clear | --state), or worldd addon \
                 --check <add-on's folder>";
    let arg = |name: &str| {
        let at = args.iter().position(|a| a == name)?;
        args.get(at + 1)
    };
    let has = |name: &str| args.iter().any(|a| a == name);
    if let Some(folder) = arg("--check") {
        return check(Path::new(folder)).map(|tried| tried.said());
    }
    let dir = Path::new(arg("--dir").ok_or(usage)?);
    let wish = |value| crate::paces::wish(dir, KEY, Json::Obj(vec![(WEATHER.to_owned(), value)]));
    match (arg("--weather"), has("--clear"), has("--state")) {
        (Some(file), false, false) => {
            if !dir.join("world.json").is_file() {
                return Err(format!("{}: no world's folder", dir.display()));
            }
            let Tried { named, bytes, .. } = checked(Path::new(file))?;
            let at = file_of(dir, &named.module);
            std::fs::create_dir_all(dir.join(FOLDER)).map_err(|e| e.to_string())?;
            crate::view_out::write_whole(&at, &bytes).map_err(why)?;
            let name = named.name.as_str();
            wish(Json::Obj(vec![
                ("name".to_owned(), Json::s(name)),
                ("module".to_owned(), Json::s(&to_hex(&named.module))),
            ]))?;
            Ok(format!("weather: {name}, from the next start"))
        }
        (None, true, false) => {
            wish(Json::s("none"))?;
            Ok("weather: the core's own, from the next start".to_owned())
        }
        (None, false, true) => state(dir),
        _ => Err(usage.to_owned()),
    }
}

/// A rule a world takes: its module loads, and it has an answer for each of [`TRIED`] days.
pub struct Tried {
    pub named: Named,
    pub bytes: Vec<u8>,
    module: Loaded,
    /// The most steps it took for one of them.
    steps: u64,
    /// The days its folder's own test names ([`check`]).
    pub days: Vec<i64>,
}

/// Days asked before a rule is taken: a year from 1 Jan 2027.
const TRIED: std::ops::Range<i64> = 20_819..21_184;

impl Tried {
    /// The rule's answer for the day `day` of a world with the seed `seed`, and the steps it took.
    pub fn answer(&self, day: i64, seed: u64) -> R<(Option<[u8; SLOTS]>, u64)> {
        let (date, weekday) = sky::civil_from_days(day);
        let asked = Asked {
            day,
            weekday,
            date,
            seed,
        };
        let (kinds, steps) = answer(&self.module, &asked)?;
        daylight::checked(Ok(kinds)).map(|kinds| (kinds, steps))
    }

    /// What it costs, and that its own test holds.
    pub fn said(&self) -> String {
        format!(
            "{}: a world takes it. {} bytes, at most {FILE_MOST}; {} steps for the dearest day of 2027, at most \
             {STEPS_MOST}; days its days.json names, all as it says: {}",
            self.named.name.as_str(),
            self.bytes.len(),
            self.steps,
            self.days.len()
        )
    }
}

/// The module of the file at `path`, named after it, once it loads and answers for each of [`TRIED`] days.
fn checked(path: &Path) -> R<Tried> {
    let stem = path.file_stem().and_then(|s| s.to_str());
    let name = stem.and_then(called).ok_or(
        "a rule is called as its file is: a small letter, then small letters, digits, _ and -, at most 40",
    )?;
    let bytes = match bytes_at(path) {
        Err(e) if e.starts_with("addon-missing") => {
            Err(format!("{}: no such file", path.display()))
        }
        said => said,
    }?;
    let mut module = vec![SHA2_256, 32];
    module.extend(sha256(&bytes));
    let mut tried = Tried {
        module: guarded(|| Loaded::load(&bytes, &module))?,
        named: Named { name, module },
        bytes,
        steps: 0,
        days: Vec::new(),
    };
    for day in TRIED {
        let (_, steps) = (tried.answer(day, SEED_TRIED))
            .map_err(|e| format!("tried for {}: {e}", date(sky::civil_from_days(day).0)))?;
        tried.steps = tried.steps.max(steps);
    }
    Ok(tried)
}

/// The day number of `text`, a date as [`date`] writes it.
fn day_of(text: &str) -> Option<i64> {
    let parts: Vec<i64> = (text.split('-').map(|p| p.parse().ok())).collect::<Option<_>>()?;
    let [y, m, d] = <[i64; 3]>::try_from(parts).ok()?;
    let plain = (0..=9999).contains(&y) && (1..=12).contains(&m) && (1..=31).contains(&d);
    let day = plain.then(|| sky::days_from_civil(y, m, d))?;
    (date(sky::civil_from_days(day).0) == text).then_some(day)
}

/// An add-on's folder `dir` as it is handed in (#10896): its module, called as the folder is (`-` as `_`), is one a world
/// takes, and for each day its `days.json` names it answers what stands there, in a world whose seed is [`SEED_TRIED`]:
/// twelve kinds, or null for a day it leaves to the core. One day at least has kinds, else nothing of it was seen.
pub fn check(dir: &Path) -> R<Tried> {
    as_handed_in(dir).map_err(|e| one_line(&e))
}

fn as_handed_in(dir: &Path) -> R<Tried> {
    let folder = dir.file_name().and_then(|n| n.to_str()).unwrap_or_default();
    let mut tried = checked(&dir.join(format!("{}.wasm", folder.replace('-', "_"))))?;
    let bytes = read_most(&dir.join("days.json"), DAYS_MOST)
        .map_err(|e| format!("days.json: {e}"))?
        .ok_or_else(|| format!("days.json: more than {DAYS_MOST} bytes"))?;
    let text = std::str::from_utf8(&bytes).map_err(|e| format!("days.json: {e}"))?;
    let days = json::parse(text).map_err(|e| format!("days.json: {e}"))?;
    let days = (days.obj().filter(|days| !days.is_empty()))
        .ok_or("days.json: {\"2027-03-04\": [twelve kinds, 0 to 5], or null}, one day at least")?;
    for (on, want) in days {
        let day = day_of(on)
            .ok_or_else(|| format!("days.json: \"{on}\" is no day; one is written 2027-03-04"))?;
        let (kinds, _) =
            (tried.answer(day, SEED_TRIED)).map_err(|e| format!("days.json: {on}: {e}"))?;
        let got = kinds.map_or(Json::Null, |kinds| {
            Json::Arr(kinds.iter().map(|k| Json::Int(i128::from(*k))).collect())
        });
        if got != *want {
            let (want, got) = (want.to_json(), got.to_json());
            return Err(format!(
                "days.json: {on} is {want}, and the rule answers {got}"
            ));
        }
        tried.days.push(day);
    }
    if days.iter().all(|(_, want)| *want == Json::Null) {
        return Err(
            "days.json: null for each day; one day at least shows the weather it answers"
                .to_owned(),
        );
    }
    Ok(tried)
}

/// How the weather's rule of the world folder `dir` stands: what `world.json` wishes, and what the running world said last,
/// its age by the machine's clock: this is the host's command, not a world.
#[allow(clippy::disallowed_methods)]
fn state(dir: &Path) -> R<String> {
    let text = |name: &str| std::fs::read_to_string(dir.join(name));
    let meta = json::parse(&text("world.json").map_err(|e| format!("world.json: {e}"))?)?;
    let told = text("health.json").ok().and_then(|t| json::parse(&t).ok());
    let age = std::fs::metadata(dir.join("health.json"))
        .and_then(|m| m.modified())
        .ok()
        .and_then(|at| at.elapsed().ok())
        .map(|d| d.as_secs());
    Ok(stands(&wished(&meta)?, told.as_ref().zip(age)))
}

/// [`state`]'s words, from the wish and the world's last word with its age in seconds.
fn stands(wish: &Option<Option<Named>>, told: Option<(&Json, u64)>) -> String {
    let rule = told.and_then(|(t, _)| t.get(KEY)?.get(WEATHER));
    let text = |k: &str| rule.and_then(|r| r.get(k)).and_then(Json::str);
    let left_off = rule.and_then(|r| r.get(LEFT_OFF)) == Some(&Json::Bool(true));
    let mut said = match (text("name"), text("skipped_since"), text("because")) {
        (None, ..) => "weather: the core's own".to_owned(),
        (Some(name), ..) if left_off => format!(
            "weather: the core's own; the rule {name} of the world this one was copied from is left off, {}",
            adds(name)
        ),
        (Some(name), None, _) => {
            format!(
                "weather: {name}, used since {}",
                text("on_since").unwrap_or("?")
            )
        }
        (Some(name), Some(since), because) => format!(
            "weather: {name}, skipped since {since}, because {}; the core's own weather instead",
            because.unwrap_or("?")
        ),
    };
    match told {
        None => said.push_str(" (the world has not run yet)"),
        Some((_, age)) if age > FRESH_S => {
            said.push_str(&format!(
                " (the world does not run; its last word, {age} s ago)"
            ));
        }
        Some(_) => {}
    }
    let module = text("module").and_then(|m| from_hex(m).ok());
    match wish {
        Some(Some(w)) if Some(&w.module) != module.as_ref() => {
            said.push_str(&format!(
                "; asked for from the next start: {}",
                w.name.as_str()
            ));
        }
        Some(None) if module.is_some() => {
            said.push_str("; asked for from the next start: the core's own")
        }
        _ => {}
    }
    said
}

#[cfg(test)]
mod tests;
