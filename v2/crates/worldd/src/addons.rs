//! A world's own rules with code (#10895): an add-on is a code hatch's module ([`replica::hatch`]) in the world's folder,
//! which answers one [`Question`] of the core for that world: what weather a day has ([`sim::daylight::Rule`]), how fast a
//! Soul goes on a walk ([`pace`], #11543), or whether it may do an act ([`act`], #11558).
//!
//! - **Off unless a host sets one**, for one world at a time: `worldd addon` ([`run`]) checks the module, keeps it as
//!   `<world>/addons/1220<hash>.wasm` and writes the wish into `world.json`, from the next start. That start's first tick
//!   writes the world's root ([`replica::addons::F_ADDONS`]), which says what holds from then on. A world has at most one
//!   rule for each question, set and cleared by itself.
//! - **A copy leaves it off** (#11040). A rule runs only while this world's own `world.json` asks for it. A fork's asks for
//!   none, so the rule its root brought along is not run, whether or not its file lies in the folder: the root is set back
//!   to none, and the host is told what was left off and how to add it. Nobody's code starts by itself in another's world.
//! - **Only where the server is started for it** (`worldd serve --addons`, as `v2/tools/dev/run.sh` does). The servers of
//!   other people's worlds are never started so: without the word no file here is opened, whatever a folder brings along,
//!   and a root that names a rule is set back to none.
//! - **It cannot stop its world.** The interpreter gives a rule nothing but the day, the walk or the act it is asked for,
//!   limits its memory and counts its steps. Whatever goes wrong with one, its file missing among it, is answered by the
//!   core, and the host is told since when and why (`addons` in `health.json`, `worldd addon --state`).

pub mod act;
pub mod pace;

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io::Read;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};

use replica::addons::{Held, Named, Question};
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

/// `world.json`'s key, and `health.json`'s. Under it each question by its own word ([`Question::word`]).
const KEY: &str = "addons";
/// The folder of a world's modules, in its own.
pub const FOLDER: &str = "addons";
/// The most bytes a module's file may have: read no further.
const FILE_MOST: u64 = 1 << 20;
/// The most bytes a rule's own test may have, about a thousand days: read no further.
const TEST_MOST: u64 = 64 << 10;
/// The most characters of a refusal that are told.
const SAID_MOST: usize = 400;
/// The seed of the world a rule is tried for.
pub const SEED_TRIED: u64 = 1;
/// The seeds of the worlds a rule is asked for its days ahead in ([`ahead`]).
const SEEDS_AHEAD: [u64; 3] = [SEED_TRIED, 2, 987_654_321];
/// The most days ahead a rule is asked for.
const AHEAD_MOST: i64 = 400;
/// The most steps a rule may take for one day.
const STEPS_MOST: u64 = 100_000;
/// How old `health.json` may be, in seconds, for a world that runs: it is written every [`crate::measures::EVERY`].
const FRESH_S: u64 = 30;

/// What the host wishes of a world's rules, by their questions: a rule, or none in the core's place. A question it says
/// nothing of is not there.
pub type Wishes = BTreeMap<Question, Option<Named>>;

/// What a start is told of its world's rules: the folder of the world, and what `world.json` wishes ([`wished`]).
pub struct Start {
    pub dir: PathBuf,
    pub asked: Wishes,
}

/// What a start sets in the place of the rule its world's root names for one question: a rule, or none for the core's own
/// answer. None at all: the root's stands.
type Next<T> = Option<Option<(Named, T)>>;

/// The rules a start sets, until the root has them.
#[derive(Default)]
pub struct Sets {
    pub weather: Next<Rule>,
    pub pace: Next<Own>,
    pub act: Next<Own>,
}

/// A start's rules, opened before its clock runs.
pub struct Opened {
    /// The rules the root names: up to this start's first tick and, when no other is asked for, after it.
    pub weather: Option<Rule>,
    pub pace: Option<Own>,
    pub act: Option<Own>,
    /// What the host is told of them.
    pub on: On,
    pub sets: Sets,
}

/// A rule that is asked as Souls act, and why it last failed, until the host has been told.
pub struct Own {
    name: Name,
    module: R<Loaded>,
    failed: RefCell<Option<String>>,
}

impl Own {
    fn new(named: &Named, module: R<Loaded>) -> Own {
        Own {
            name: named.name.clone(),
            module,
            failed: RefCell::new(None),
        }
    }

    /// What its author calls it.
    fn name(&self) -> &str {
        self.name.as_str()
    }

    /// Why its module does not load, if so: it then fails whenever it is asked.
    pub(crate) fn unloaded(&self) -> Option<&str> {
        self.module.as_ref().err().map(String::as_str)
    }

    /// Why it failed since this was last asked, if it did.
    pub(crate) fn failed(&self) -> Option<String> {
        self.failed.borrow_mut().take()
    }

    /// What `of` has its module say: nothing when it fails, which is kept to be told.
    fn said<T>(&self, of: impl FnOnce(&Loaded) -> R<Option<T>>) -> Option<T> {
        let said = match &self.module {
            Ok(module) => of(module),
            Err(e) => Err(e.clone()),
        };
        said.unwrap_or_else(|e| {
            *self.failed.borrow_mut() = Some(e);
            None
        })
    }
}

fn why(r: Refusal) -> String {
    if r.detail.is_empty() {
        r.name.to_owned()
    } else {
        format!("{}: {}", r.name, r.detail)
    }
}

/// The rule `world.json` wishes for `question`: none when it says nothing of one (the root's word stands), `Some(None)` for
/// the core's own answer, an error when what it says does not read.
pub fn wished(meta: &Json, question: Question) -> R<Option<Option<Named>>> {
    let word = question.word();
    let Some(v) = meta.get(KEY).and_then(|a| a.get(word)) else {
        return Ok(None);
    };
    if v.str() == Some("none") {
        return Ok(Some(None));
    }
    let text = |k: &str| v.get(k).and_then(Json::str);
    let named = text("name")
        .and_then(called)
        .zip(text("module").and_then(|m| from_hex(m).ok()));
    let (name, module) = named.ok_or_else(|| {
        format!("world.json: addons.{word} is \"none\" or a rule's name and module")
    })?;
    Ok(Some(Some(Named { name, module })))
}

/// All `world.json` wishes for ([`wished`]). Where it does not read the core answers, and the host is told.
pub fn wishes(meta: &Json) -> Wishes {
    let of = |q: Question| match wished(meta, q) {
        Ok(asked) => asked.map(|asked| (q, asked)),
        Err(e) => {
            eprintln!("worldd: add-on: {e}; the core's own {}", q.word());
            Some((q, None))
        }
    };
    Question::ALL.into_iter().filter_map(of).collect()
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
            || matches!(c, '\u{ad}' | '\u{61c}' | '\u{180e}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}'
                | '\u{2060}'..='\u{2069}' | '\u{feff}' | '\u{e0000}'..='\u{e0fff}')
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

/// The module of the rule `named` in the world folder `dir`, or why it does not load: such a rule fails whenever it is asked.
fn loaded(dir: &Path, named: &Named) -> R<Loaded> {
    let bytes = bytes_at(&file_of(dir, &named.module))?;
    guarded(|| Loaded::load(&bytes, &named.module))
}

/// The weather's rule of `module`.
fn weather(_: &Named, module: R<Loaded>) -> Rule {
    Box::new(move |day: &Asked| match &module {
        Ok(module) => answer(module, day).map(|(kinds, _)| kinds),
        Err(e) => Err(e.clone()),
    })
}

/// The rules of the world `tree` at a start: those its root names and those `start` asks for in their place, all read from
/// the world's folder. With no `start`, on a server that runs none, no file is opened and none is asked for; nor for a
/// world whose own `world.json` names none, a copy of the one that did.
pub fn open(start: Option<Start>, tree: &Tree, cal: Option<&Calendar>) -> Opened {
    let root = tree.node(tree.root());
    let held = match root.map_or(Ok(Held::default()), |r| replica::addons::read(r.fields())) {
        Ok(held) => held,
        Err(e) => {
            eprintln!("worldd: add-on: {e}; the core answers for all of them");
            Held::default()
        }
    };
    let mut on = On::default();
    let start = start.as_ref();
    let (weather, weather_next) = one(Question::Weather, start, &held, cal, &mut on, weather);
    let (pace, pace_next) = one(Question::Pace, start, &held, cal, &mut on, Own::new);
    let (act, act_next) = one(Question::Act, start, &held, cal, &mut on, Own::new);
    Opened {
        weather,
        pace,
        act,
        on,
        sets: Sets {
            weather: weather_next,
            pace: pace_next,
            act: act_next,
        },
    }
}

/// [`open`] for one `question`, whose rule `make` makes of its module: the one the root names, and what this start sets.
fn one<T>(
    question: Question,
    start: Option<&Start>,
    held: &Held,
    cal: Option<&Calendar>,
    on: &mut On,
    make: fn(&Named, R<Loaded>) -> T,
) -> (Option<T>, Next<T>) {
    let held = held.rules.get(&question);
    let Some(start) = start else {
        if let Some((named, _)) = held {
            let (name, word) = (named.name.as_str(), question.word());
            println!(
                "worldd: add-on: this server runs none; the {word}'s rule {name} is set back to none"
            );
        }
        return (None, held.is_some().then_some(None));
    };
    let asked = start.asked.get(&question);
    if asked.is_none()
        && let Some((named, _)) = held
    {
        on.left_off(question, named);
        return (None, Some(None));
    }
    let next = asked
        .filter(|asked| asked.as_ref() != held.map(|h| &h.0))
        .map(|asked| {
            (asked.clone()).map(|named| {
                let rule = make(&named, loaded(&start.dir, &named));
                (named, rule)
            })
        });
    let rule = held.map(|(named, since)| {
        let module = loaded(&start.dir, named);
        if next.is_none() {
            on.set(question, Some(named.clone()), *since, cal);
            on.tell(question, None, module.as_ref().err().map(String::as_str));
        }
        make(named, module)
    });
    (rule, next)
}

/// `health.json`'s word for a rule that was left off: of the world this one was copied from.
const LEFT_OFF: &str = "left_off";

/// How the host adds the rule `name` for `question` that a copy left off.
fn adds(question: Question, name: &str) -> String {
    format!(
        "`worldd addon --dir <this world's folder> --{} {name}.wasm` adds it from the next start, with the file from \
         whoever made that world",
        question.word()
    )
}

fn date([y, m, d]: [i64; 3]) -> String {
    format!("{y:04}-{m:02}-{d:02}")
}

/// What the host of a running world is told of the rules it goes by: a line for each change, and `addons` in
/// `health.json`, whose own thread writes it.
#[derive(Default)]
pub struct On {
    of: BTreeMap<Question, Told>,
}

struct Told {
    named: Named,
    since: String,
    /// What was told last: that the rule is used, or why it failed.
    told: Option<Option<String>>,
    said: Json,
}

impl On {
    /// The world goes by `rule` for `question` since world time `since`, told as the local day of `cal`; or by the core.
    pub fn set(
        &mut self,
        question: Question,
        rule: Option<Named>,
        since: Micros,
        cal: Option<&Calendar>,
    ) {
        let day = cal
            .and_then(|c| c.local(since).ok())
            .map(|l| l.div_euclid(DAY_US));
        let told = rule.map(|named| Told {
            named,
            since: day.map_or_else(String::new, |d| date(sky::civil_from_days(d).0)),
            told: None,
            said: Json::Null,
        });
        match told {
            Some(told) => self.of.insert(question, told),
            None => self.of.remove(&question),
        };
    }

    /// Tells the host how the rule for `question` does: used, or failed on local day `day` (at this start, when that is
    /// none) for `failed`. Only a change is told. The weather's is asked for each day anew and may do well again; the
    /// others are asked for each walk or act, so their first failure is told and stands until the next start.
    pub fn tell(&mut self, question: Question, day: Option<i64>, failed: Option<&str>) {
        let Some(on) = self.of.get_mut(&question) else {
            return;
        };
        let failed = failed.map(str::to_owned);
        let has_failed = matches!(on.told, Some(Some(_)));
        if on.told.as_ref() == Some(&failed) || (question != Question::Weather && has_failed) {
            return;
        }
        let (name, word) = (on.named.name.as_str(), question.word());
        let mut said = vec![
            ("name".to_owned(), Json::s(name)),
            ("module".to_owned(), Json::s(&to_hex(&on.named.module))),
            ("on_since".to_owned(), Json::s(&on.since)),
        ];
        match &failed {
            None => println!("worldd: add-on: the {word} goes by the rule {name}"),
            Some(e) => {
                let since = day.map_or_else(
                    || "this start".to_owned(),
                    |d| date(sky::civil_from_days(d).0),
                );
                eprintln!(
                    "worldd: add-on: the {word}'s rule {name} {}",
                    fails(question, &since, e)
                );
                said.push(("skipped_since".to_owned(), Json::s(&since)));
                said.push(("because".to_owned(), Json::s(e)));
            }
        }
        on.said = Json::Obj(said);
        on.told = Some(failed);
        self.show();
    }

    /// Tells the host of a copy that `named`, which the world it is a copy of goes by, does not run here.
    fn left_off(&mut self, question: Question, named: &Named) {
        let (name, word) = (named.name.as_str(), question.word());
        println!(
            "worldd: add-on: the {word}'s rule {name} of the world this one was copied from is left off; {}",
            adds(question, name)
        );
        self.set(question, Some(named.clone()), 0, None);
        if let Some(on) = self.of.get_mut(&question) {
            on.said = Json::Obj(vec![
                ("name".to_owned(), Json::s(name)),
                (LEFT_OFF.to_owned(), Json::Bool(true)),
            ]);
        }
        self.show();
    }

    fn show(&self) {
        let told = self.of.iter().filter(|(_, on)| on.said != Json::Null);
        let all = told.map(|(q, on)| (q.word().to_owned(), on.said.clone()));
        crate::measures::ADDONS.set_json(Json::Obj(all.collect()).to_json());
    }
}

/// What became of a rule for `question` that failed first on `since` because of `because`, and what holds instead.
fn fails(question: Question, since: &str, because: &str) -> String {
    match question {
        Question::Weather => {
            format!("is skipped since {since}, because {because}; the core's own weather instead")
        }
        Question::Pace => format!(
            "fails since {since}, because {because}; such a walk goes at the world's own pace"
        ),
        Question::Act => {
            format!("fails since {since}, because {because}; it is then against nothing")
        }
    }
}

/// `worldd addon --dir <world folder> --weather <file.wasm>`: the world's weather goes by this rule from its next start,
/// with `--pace <file.wasm>` how fast its Souls walk does, and with `--act <file.wasm>` what they may do; `--clear`, by the
/// core's own again, all of it or the one named after it; `--state`, how it stands now. `worldd addon --check <folder>`
/// needs no world: it says of an add-on's folder what handing it in asks first ([`check`]).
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
    let usage = "usage: worldd addon --dir <world folder> (--weather <file.wasm> | --pace <file.wasm> | --act \
                 <file.wasm> | --clear [weather | pace | act] | --state), or worldd addon --check <add-on's folder>, or \
                 worldd addon --ahead <a weather's file.wasm> --from <2027-03-04> --days <n>";
    let arg = |name: &str| {
        let at = args.iter().position(|a| a == name)?;
        args.get(at + 1)
    };
    let has = |name: &str| args.iter().any(|a| a == name);
    if let Some(folder) = arg("--check") {
        return check(Path::new(folder)).map(|tried| tried.said());
    }
    if let Some(file) = arg("--ahead") {
        let days = arg("--days").and_then(|n| n.parse().ok());
        let (Some(from), Some(days)) = (arg("--from").and_then(|d| day_of(d)), days) else {
            return Err(usage.to_owned());
        };
        return ahead(Path::new(file), from, days);
    }
    let dir = Path::new(arg("--dir").ok_or(usage)?);
    let files: Vec<(Question, &String)> = (Question::ALL.into_iter())
        .filter_map(|q| Some((q, arg(&format!("--{}", q.word()))?)))
        .collect();
    match (&files[..], has("--clear"), has("--state")) {
        ([(question, file)], false, false) => {
            if !dir.join("world.json").is_file() {
                return Err(format!("{}: no world's folder", dir.display()));
            }
            let Tried { named, bytes, .. } = checked(Path::new(file), *question)?;
            let at = file_of(dir, &named.module);
            std::fs::create_dir_all(dir.join(FOLDER)).map_err(|e| e.to_string())?;
            crate::view_out::write_whole(&at, &bytes).map_err(why)?;
            let name = named.name.as_str();
            let rule = Json::Obj(vec![
                ("name".to_owned(), Json::s(name)),
                ("module".to_owned(), Json::s(&to_hex(&named.module))),
            ]);
            wish(dir, &[*question], &rule)?;
            Ok(format!("{}: {name}, from the next start", question.word()))
        }
        ([], true, false) => {
            // A word after it that is no question clears nothing, least of all everything.
            let word = arg("--clear").filter(|a| !a.starts_with("--"));
            let one = word.and_then(|w| Question::ALL.into_iter().find(|q| q.word() == w));
            if let (Some(word), None) = (word, one) {
                return Err(format!("--clear {word}: no rule is called so; {usage}"));
            }
            // With none named, each it has a wish for, and the weather in any case.
            let has = |q: &Question| {
                *q == Question::Weather
                    || meta(dir).is_some_and(|m| m.get(KEY).and_then(|a| a.get(q.word())).is_some())
            };
            let of = one.map_or_else(
                || Question::ALL.into_iter().filter(has).collect(),
                |q| vec![q],
            );
            wish(dir, &of, &Json::s("none"))?;
            let said = of
                .iter()
                .map(|q| format!("{}: the core's own, from the next start", q.word()));
            Ok(said.collect::<Vec<_>>().join("\n"))
        }
        ([], false, true) => state(dir),
        _ => Err(usage.to_owned()),
    }
}

/// The `world.json` of the world folder `dir`, when there is one that reads.
fn meta(dir: &Path) -> Option<Json> {
    json::parse(&std::fs::read_to_string(dir.join("world.json")).ok()?).ok()
}

/// Writes into the `world.json` of `dir` that its host wishes `rule` for each of `questions`; what it wishes for another
/// stays.
fn wish(dir: &Path, questions: &[Question], rule: &Json) -> R<()> {
    let had = meta(dir).and_then(|m| m.get(KEY).and_then(Json::obj).map(<[_]>::to_vec));
    let mut all = had.unwrap_or_default();
    all.retain(|(k, _)| !questions.iter().any(|q| q.word() == k));
    all.extend(
        questions
            .iter()
            .map(|q| (q.word().to_owned(), rule.clone())),
    );
    crate::paces::wish(dir, KEY, Json::Obj(all))
}

/// A rule a world takes: its module loads, and it has an answer for each day of [`DAYS`], each walk of [`pace::tried`] or
/// each act of [`act::tried`].
pub struct Tried {
    pub question: Question,
    pub named: Named,
    pub bytes: Vec<u8>,
    module: Loaded,
    /// The most steps it took for one of them.
    steps: u64,
    /// What its folder's own test names ([`check`]): how many days, walks or acts, and the days.
    asked: usize,
    pub days: Vec<i64>,
}

/// Days asked before a weather rule is taken: a year from 1 Jan 2027.
const DAYS: std::ops::Range<i64> = 20_819..21_184;

impl Tried {
    /// The weather rule's answer for the day `day` of a world with the seed `seed`, and the steps it took.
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

    /// Asks it for all it is tried with, the most steps it took kept.
    fn tried(mut self) -> R<Tried> {
        let most = match self.question {
            Question::Weather => DAYS
                .map(|day| {
                    (self.answer(day, SEED_TRIED).map(|(_, steps)| steps)).map_err(|e| {
                        format!("tried for {}: {e}", date(sky::civil_from_days(day).0))
                    })
                })
                .collect::<R<Vec<u64>>>(),
            Question::Pace => pace::tried()
                .map(|walk| {
                    (pace::answer(&self.module, &walk).map(|(_, steps)| steps))
                        .map_err(|e| format!("tried for {walk:?}: {e}"))
                })
                .collect(),
            Question::Act => act::tried()
                .map(|asked| {
                    // The reason first: what an act tells is long, and a line is cut at SAID_MOST.
                    (act::answer(&self.module, &asked).map(|(_, steps)| steps))
                        .map_err(|e| format!("{e}; tried for {asked:?}"))
                })
                .collect(),
        }?;
        self.steps = most.into_iter().max().unwrap_or(0);
        Ok(self)
    }

    /// What it costs, and that its own test holds.
    pub fn said(&self) -> String {
        let (one, most, named) = match self.question {
            Question::Weather => ("the dearest day of 2027", STEPS_MOST, "days"),
            Question::Pace => ("the dearest walk", pace::STEPS_MOST, "walks"),
            Question::Act => ("the dearest act", act::STEPS_MOST, "acts"),
        };
        let test = test_of(self.question);
        format!(
            "{}: a world takes it. {} bytes, at most {FILE_MOST}; {} steps for {one}, at most {most}; {named} its {test} \
             names, all as it says: {}",
            self.named.name.as_str(),
            self.bytes.len(),
            self.steps,
            self.asked
        )
    }
}

/// The module of the file at `path`, named after it, once it loads and answers all it is tried with for `question`.
fn checked(path: &Path, question: Question) -> R<Tried> {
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
    let tried = Tried {
        question,
        module: guarded(|| Loaded::load(&bytes, &module))?,
        named: Named { name, module },
        bytes,
        steps: 0,
        asked: 0,
        days: Vec::new(),
    };
    tried.tried()
}

/// The day number of `text`, a date as [`date`] writes it.
fn day_of(text: &str) -> Option<i64> {
    let parts: Vec<i64> = (text.split('-').map(|p| p.parse().ok())).collect::<Option<_>>()?;
    let [y, m, d] = <[i64; 3]>::try_from(parts).ok()?;
    let plain = (0..=9999).contains(&y) && (1..=12).contains(&m) && (1..=31).contains(&d);
    let day = plain.then(|| sky::days_from_civil(y, m, d))?;
    (date(sky::civil_from_days(day).0) == text).then_some(day)
}

/// A day's twelve kinds as `days.json` has them, null for a day left to the core.
fn kinds_json(kinds: Option<[u8; SLOTS]>) -> Json {
    kinds.map_or(Json::Null, |kinds| {
        Json::Arr(kinds.iter().map(|k| Json::Int(i128::from(*k))).collect())
    })
}

/// What the weather rule of the file at `path` answers for `days` days from day `from` on (#11578), for the host's own
/// command: `{"by_chance": false, "days": {"2027-03-04": …}}`. A day has its twelve kinds; null when the rule leaves it to
/// the core; the reason when the rule fails on it, a day of the core's weather too. `by_chance`: worlds of other seeds have
/// other days, so these are not to be told as this world's. It needs no world and sets nothing. The rule is one a world
/// takes, asked as a world asks it: nobody has to run a stranger's file anywhere else to know what it will do.
fn ahead(path: &Path, from: i64, days: i64) -> R<String> {
    if !(1..=AHEAD_MOST).contains(&days) {
        return Err(format!("--days: 1 to {AHEAD_MOST}"));
    }
    let tried = checked(path, Question::Weather)?;
    let mut by_chance = false;
    let all = (from..from + days).map(|day| {
        let [first, others @ ..] =
            SEEDS_AHEAD.map(|seed| tried.answer(day, seed).map(|(kinds, _)| kinds));
        by_chance |= others.iter().any(|other| *other != first);
        let said = first.map_or_else(|e| Json::s(&one_line(&e)), kinds_json);
        (date(sky::civil_from_days(day).0), said)
    });
    let all = Json::Obj(all.collect());
    Ok(Json::Obj(vec![
        ("by_chance".to_owned(), Json::Bool(by_chance)),
        ("days".to_owned(), all),
    ])
    .to_json())
}

/// The file beside a rule that is its own test for `question`.
fn test_of(question: Question) -> &'static str {
    match question {
        Question::Weather => "days.json",
        Question::Pace => "paces.json",
        Question::Act => "acts.json",
    }
}

/// An add-on's folder `dir` as it is handed in (#10896): its module, called as the folder is (`-` as `_`), is one a world
/// takes, and its own test beside it holds, whose name says which question it answers. `days.json`: for each day it names, in
/// a world whose seed is [`SEED_TRIED`], the twelve kinds of weather, or null for a day it leaves to the core. `paces.json`: a
/// list of walks, each with the pace it gets ([`pace::case`]). `acts.json`: a list of acts, each with the words it is refused
/// with ([`act::case`]). One at least has an answer, else nothing of it was seen.
pub fn check(dir: &Path) -> R<Tried> {
    as_handed_in(dir).map_err(|e| one_line(&e))
}

fn as_handed_in(dir: &Path) -> R<Tried> {
    let folder = dir.file_name().and_then(|n| n.to_str()).unwrap_or_default();
    // A link that leads nowhere is there too.
    let there = |q: &Question| dir.join(test_of(*q)).symlink_metadata().is_ok();
    let tests: Vec<Question> = Question::ALL.into_iter().filter(there).collect();
    let question = match tests[..] {
        [] => Question::Weather,
        [question] => question,
        _ => {
            let tests: Vec<&str> = tests.iter().map(|q| test_of(*q)).collect();
            return Err(format!(
                "{}: an add-on answers one question, so it has one of them",
                tests.join(" and ")
            ));
        }
    };
    let module = format!("{}.wasm", folder.replace('-', "_"));
    let mut tried = checked(&dir.join(module), question)?;
    let read = |test: &str| {
        let bytes = read_most(&dir.join(test), TEST_MOST)
            .map_err(|e| format!("{test}: {e}"))?
            .ok_or_else(|| format!("{test}: more than {TEST_MOST} bytes"))?;
        let text = std::str::from_utf8(&bytes).map_err(|e| format!("{test}: {e}"))?;
        json::parse(text).map_err(|e| format!("{test}: {e}"))
    };
    let test = read(test_of(question))?;
    match question {
        Question::Weather => as_its_days_say(&mut tried, &test)?,
        Question::Pace => as_its_paces_say(&mut tried, &test)?,
        Question::Act => as_its_acts_say(&mut tried, &test)?,
    }
    Ok(tried)
}

fn as_its_days_say(tried: &mut Tried, days: &Json) -> R<()> {
    let days = (days.obj().filter(|days| !days.is_empty()))
        .ok_or("days.json: {\"2027-03-04\": [twelve kinds, 0 to 6], or null}, one day at least")?;
    for (on, want) in days {
        let day = day_of(on)
            .ok_or_else(|| format!("days.json: \"{on}\" is no day; one is written 2027-03-04"))?;
        let (kinds, _) =
            (tried.answer(day, SEED_TRIED)).map_err(|e| format!("days.json: {on}: {e}"))?;
        let got = kinds_json(kinds);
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
    tried.asked = days.len();
    Ok(())
}

fn as_its_paces_say(tried: &mut Tried, walks: &Json) -> R<()> {
    let walks = (walks.arr().filter(|walks| !walks.is_empty())).ok_or(
        "paces.json: a list of walks, one at least: [{\"weather\": \"rain\", \"pace\": 150}]",
    )?;
    let mut seen = false;
    for (n, walk) in walks.iter().enumerate() {
        let n = n + 1;
        let (asked, want) = pace::case(walk).map_err(|e| format!("paces.json: walk {n}: {e}"))?;
        let (got, _) = pace::answer(&tried.module, &asked)
            .map_err(|e| format!("paces.json: walk {n}: {e}"))?;
        if got != want {
            let said = |p: Option<i64>| p.map_or("null".to_owned(), |p| p.to_string());
            let (want, got) = (said(want), said(got));
            return Err(format!(
                "paces.json: walk {n} has the pace {want}, and the rule answers {got}"
            ));
        }
        seen |= got.is_some();
    }
    if !seen {
        return Err(
            "paces.json: null for each walk; one walk at least shows the pace it answers"
                .to_owned(),
        );
    }
    tried.asked = walks.len();
    Ok(())
}

fn as_its_acts_say(tried: &mut Tried, acts: &Json) -> R<()> {
    let acts = (acts.arr().filter(|acts| !acts.is_empty())).ok_or(
        "acts.json: a list of acts, one at least: [{\"act\": \"take\", \"hands\": 1, \"says\": \"One each, please.\"}]",
    )?;
    let mut seen = false;
    for (n, of) in acts.iter().enumerate() {
        let n = n + 1;
        let (asked, want) = act::case(of).map_err(|e| format!("acts.json: act {n}: {e}"))?;
        let (got, _) =
            act::answer(&tried.module, &asked).map_err(|e| format!("acts.json: act {n}: {e}"))?;
        if got != want {
            let said = |s: Option<String>| s.map_or("null".to_owned(), |s| Json::s(&s).to_json());
            let (want, got) = (said(want), said(got));
            return Err(format!(
                "acts.json: act {n} says {want}, and the rule answers {got}"
            ));
        }
        seen |= got.is_some();
    }
    if !seen {
        return Err(
            "acts.json: null for each act; one act at least shows the words it is refused with"
                .to_owned(),
        );
    }
    tried.asked = acts.len();
    Ok(())
}

/// How the rules of the world folder `dir` stand, a line for each question it has something to say of, the weather in any
/// case: what `world.json` wishes, and what the running world said last, its age by the machine's clock: this is the host's
/// command, not a world.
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
    let told = told.as_ref().zip(age);
    let mut lines = Vec::new();
    for q in Question::ALL {
        let wish = wished(&meta, q)?;
        let word = told.and_then(|(t, _)| t.get(KEY)?.get(q.word()));
        if q == Question::Weather || matches!(wish, Some(Some(_))) || word.is_some() {
            lines.push(stands(q, &wish, told));
        }
    }
    Ok(lines.join("\n"))
}

/// [`state`]'s words for `question`, from the wish and the world's last word with its age in seconds.
fn stands(question: Question, wish: &Option<Option<Named>>, told: Option<(&Json, u64)>) -> String {
    let word = question.word();
    let rule = told.and_then(|(t, _)| t.get(KEY)?.get(word));
    let text = |k: &str| rule.and_then(|r| r.get(k)).and_then(Json::str);
    let left_off = rule.and_then(|r| r.get(LEFT_OFF)) == Some(&Json::Bool(true));
    let mut said = match (text("name"), text("skipped_since"), text("because")) {
        (None, ..) => format!("{word}: the core's own"),
        (Some(name), ..) if left_off => format!(
            "{word}: the core's own; the rule {name} of the world this one was copied from is left off, {}",
            adds(question, name)
        ),
        (Some(name), None, _) => {
            format!(
                "{word}: {name}, used since {}",
                text("on_since").unwrap_or("?")
            )
        }
        // The weather's is not used while it fails; the others are, for each walk or act they do not fail for.
        (Some(name), Some(since), because) => {
            let fails = fails(question, since, because.unwrap_or("?"));
            let fails = fails.strip_prefix("is ").unwrap_or(&fails);
            format!("{word}: {name}, {fails}")
        }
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
