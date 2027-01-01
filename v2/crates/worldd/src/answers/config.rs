//! What the answers are set up with: [`Config`].

use super::*;

pub struct Config {
    /// How many edits and undos the clock has handed off to be dropped ([`Clock::let_go`]).
    #[cfg(test)]
    pub(super) let_go: Arc<std::sync::atomic::AtomicUsize>,
    /// How many edits' build steps the clock holds after a tick's edits (#10197).
    #[cfg(test)]
    pub(super) steps_held: Arc<std::sync::atomic::AtomicUsize>,
    /// Debug-only observation of the live map after a form's atomic effect/map commit (#7820).
    #[cfg(any(test, debug_assertions))]
    pub(super) form_committed: Option<FormCommitHook>,
    /// A debug build's test rendezvous after a part's maps are checked (#7760, [`Config::test_part_checked`]).
    #[cfg(any(test, debug_assertions))]
    pub(super) part_checked: Option<PartCheckHook>,
    /// A debug build's test rendezvous before the place classes judged again are answered (#8788,
    /// [`Config::test_places_judged`]).
    #[cfg(any(test, debug_assertions))]
    pub(super) places_judged: Option<PlacesJudgedHook>,
    /// Called as a debug build plans a set-down ([`Config::test_set_down_planned`]).
    #[cfg(any(test, debug_assertions))]
    pub(super) set_down_planned: Option<SetDownPlannedHook>,
    /// Called as a debug build's checker begins a job ([`Config::test_check_begins`]).
    #[cfg(any(test, debug_assertions))]
    pub(super) check_begins: Option<check_jobs::BeginsHook>,
    /// How often a set-down is planned again ([`SET_DOWN_AGAIN`]).
    pub(super) set_down_again: u32,
    pub lineage: Scope,
    pub epoch: u64,
    /// The tick's length (K7: the loop runs at this rate).
    pub tick: Duration,
    /// The longest an act stays open, from its arrival, when its expiry is later.
    /// A release's rehearsal waits this long for the last fed intents (`supervisor::deploy::ACT_WITHIN`).
    pub deadline: Micros,
    pub checkers: usize,
    /// `<actor hex> <sequence>` appended for each fresh intent, in the order taken (I1's restart bench); ` reflex`
    /// follows when the Soul's client sent it on its own (#3764).
    pub arrivals: Option<File>,
    /// Makes the world's bodies, on the clock thread, for move intents (I4b, #3156); without them a move is refused
    /// `intent.not-a-form-on-a-node`.
    pub bodies: Option<MakeBodies>,
    pub built_bodies: Option<MakeBuiltBodies>,
    /// The clock that paces the loop; `None` is the machine's ([`Real`]). Ignored in lockstep.
    pub clock: Option<Box<dyn Pace + Send>>,
    /// Lockstep: ticks run only when asked ([`Event::RunTo`]), each after every check is back (K18).
    pub lockstep: bool,
    /// #8822, a test's planted pause: the clock thread sleeps this long before it publishes this tick's copy (6).
    #[cfg(test)]
    pub hold_publish: Option<(i64, Duration)>,
    /// #8822, a test's planted pause: each of this world's checker threads sleeps this long before it takes a copy for
    /// an act, as a thread held back by a busy machine would. Zero, none.
    #[cfg(test)]
    pub hold_check: Duration,
    /// #3915, a test's planted word: the standing front of every crew is taken to stand at its approach, where its
    /// carriers are asked to stand exactly ([`Engine::member_follow_arrival`]).
    #[cfg(test)]
    pub at_approach: bool,
    /// #11928: how long a free-running world's log may go on past its newest [`STATE`]. The world's hash takes a sixth of
    /// a busy clock's time and no program reads it back, so it is written once a second; a part of its own follows when
    /// the world falls quiet or stops before. Zero, and lockstep always: every tick's part holds it.
    pub state_every: Micros,
    /// K5's checkpoints: their folder and the log bytes between two.
    pub checkpoints: Option<(PathBuf, u64)>,
    /// Who still needs the first checkpoint of that folder (a copied world's archive, #10936); none: it goes as others do.
    pub first_checkpoint: Option<checkpoint::First>,
    /// The newest checkpoint of that folder, already read (S5: a serve reads it once while it builds the world's facts,
    /// #5513); none: [`start`] reads it itself.
    pub restoring: Option<Option<checkpoint::Restored>>,
    /// Starts the view tier (R3) on the log, which each synced tick is handed to.
    pub views: bool,
    /// Nodes the auditor checks a tick (K11).
    pub audit: usize,
    /// The auditor's lines queued for its printer at most ([`AUDIT_LINES`]; a test shortens it to see lines dropped).
    pub audit_lines: usize,
    /// #5378: how long a Soul's client is away before it is gone ([`crate::away::GONE_AFTER`]; a test world shortens
    /// it).
    pub gone_after: Micros,
    /// `<version> <place hash hex>` appended after each tick that changed the world, the tree sealed for it (R5b's
    /// relay test checks a client's copy against it).
    pub roots: Option<File>,
    /// Stamps, the answers' block, tick phases and queue ages (O4). Off takes no stamps and adds no block.
    pub measures: bool,
    /// Where `health.json` is written every two seconds, when measures are on.
    pub health: Option<PathBuf>,
    /// The world's one creator and the kinds it pins, for edit intents (G1b, #3362); without them every edit is
    /// refused `edit.not-the-creator`.
    pub edits: Option<edit::World>,
    /// The world's one creator as its directory record names it (G1e, #3532), read again on a change: in place of
    /// `edits`'s creator, and while it names none every edit is refused `edit.not-the-creator`.
    pub creator: Option<Arc<buildsafe::Creator>>,
    /// The day, night and weather (E6) a start writes on the world node when it holds none; a world node that holds
    /// its settings keeps them. `None`: a world without settings has no sky.
    pub sky: Option<daylight::Config>,
    /// `sky`'s calendar is a stand-in (#8253): the world's zone could not be read or resolved, so it is written only on
    /// a node that holds none, and a stored calendar is kept (`daylight::settle`'s `replace`, false).
    pub sky_stand_in: bool,
    /// The kinds the release added to the world's entries since its header was made (#4954, `serve::added_kinds`), by
    /// pin: written at this start's first tick as definitions in the world's history ([`Clock::put_kinds`]), so things
    /// and activities of them are made and every copy applies them.
    pub define: Definitions,
    /// #10197: this start turns the world to tiles in blocks, as its operator asked; none for every other start.
    pub turn: Option<TilesTurn>,
    /// #7309: where the start wrote the activities it serves (`activities.json`) and the entries it served them from,
    /// so the clock writes them again when a creator defines one.
    pub served_activities: Option<(PathBuf, Vec<(String, replica::rules::json::Value)>)>,
    /// The view subscriptions' tier (#3292), handed each tick's part once it is on the disk.
    pub served: Option<crate::views::served::Feed>,
    /// K16's text store, where an intent's words are kept (V1b); a store in memory when none is given.
    pub text: Option<Arc<Store>>,
    /// Immutable imported public name bytes, attached only to delivered public record references off the clock.
    pub public_names: Arc<crate::views::names::PublicNames>,
    /// The world's stock (#4837, [`crate::stock`]): its stocked containers, which a take from one reads, and its
    /// libraries' words by reference, served beside the records that hold them as public words are.
    pub stocks: Arc<sim::forms::Stocks>,
    /// The forms of the world's things whose walk point no body reaches (#7365, [`crate::no_reach`]), which an act
    /// reads as its clients do.
    pub no_reach: Arc<crate::no_reach::NoReach>,
    /// Which body classes cannot take each place (#7671, [`crate::place_classes`]), as served: judged again where a
    /// god's edit touches it, and its file written again (#7688).
    pub place_classes: Option<crate::place_classes::Served>,
    /// The crossings kept open with no room for a whole body (#9127, [`crate::kept_ways`]): made again after an edit.
    pub kept_ways: Option<crate::kept_ways::List>,
    /// The file that keeps the creator's undo over a start ([`crate::kept_edits`]); none, and a start has no undo.
    pub kept_edits: Option<PathBuf>,
    /// What a creator's acts are tried in (#11555, [`crate::tryout`]); none, and the world refuses to try any.
    pub tries: Option<crate::tryout::Base>,
    pub library_words: Arc<BTreeMap<Id, Vec<u8>>>,
    /// Called once at start with the log's durable mark; what it gives is handed each part record as it is appended
    /// (its number and bytes): a view tier's `offer`, so a stream writer follows the world (V1b).
    pub follow: Option<Follow>,
    /// Each log record once it is on the disk, input records included, in order (C1, #3365): `worldd serve`'s own
    /// view tier and shipper read them here, off the clock thread.
    pub synced: Option<Sender<Synced>>,
    /// #6893: the world time (µs) every record before which has been sent on `synced`: raised by the answers thread
    /// after it sends a batch's records, and, once no tick waits for the disk, to the clock's newest tick. A reader of
    /// `synced` that has taken everything sent before it read this knows the world got that far, records or none.
    pub synced_to: Option<Arc<std::sync::atomic::AtomicI64>>,
    /// The clock's rate, world µs per real µs as `(num, den)` (E7b, #3516). With one, the mapping in force is
    /// published on the zone root ([`replica::time::F_CLOCK_WORLD`]) with its time effect, at the first tick of each
    /// start that applies a mapping: a first start's (world time is real time), or a new one when the rate differs
    /// from the last logged, continuous with it. `None`: world time is real time and nothing is published.
    pub rate: Option<(i64, i64)>,
    /// How long a free-running tick waits for each of the bodies' planner batches (K18b); `None` is a tenth of a tick.
    pub planner_wait: Option<Duration>,
    /// A replay's planner batches (K18b): the recorder's `Planned` inputs, body time µs and batches taken there.
    pub planned: BTreeMap<u64, u64>,
    /// A replay's late ticks (#8614): the recorder's `Late` inputs, each tick and the world time µs the acts it took
    /// had their open time counted from.
    pub late: BTreeMap<u64, u64>,
    /// #9464: this build, by which a load that ended the world is tried again only by another ([`crate::stalled`]).
    pub build: String,
    /// #9464: what the start's note says the run before ended itself on.
    pub note: Option<crate::stalled::Note>,
    /// #9464: a replay's word of the loads left held, by tick: the recorder's `Edit` inputs of the crews' nodes.
    /// `None` live.
    pub left_held: Option<BTreeMap<u64, BTreeMap<Id, crate::stalled::Left>>>,
    /// #9464: what the clock is working on, which the watchdog reads.
    pub work: Arc<crate::stalled::Work>,
    /// The most bytes of waiting ticks one batch takes to the disk ([`BATCH_BYTES`]; a test sets fewer).
    pub batch_bytes: u64,
    /// The world's rules and its activity kinds, for the engine's own acts (C2: activities, offers, carrying);
    /// without them those acts are refused `engine-acts-off`.
    pub engine: Option<(replica::tree::Rules, Vec<replica::activity::ActivityKind>)>,
    /// What the world's facts say of the points their things list: a smaller one of its kind is given no place a release
    /// adds, and a point that is no place gives its number up ([`crate::engine::added_slot_rows`]). Empty, none is known.
    pub laid: Arc<import_eden::FactPlaces>,
    /// What the start's maps found of the boxes its things get for the first time; empty, the log looks by itself (#12015).
    pub judged: Arc<crate::decks::Once>,
    /// Joins and leaves (C3, #3367): a Soul's first intent births its body here; none, the Souls' bodies are the
    /// ones [`Config::bodies`] makes.
    pub join: Option<Join>,
    /// How fast a walk, a jog and a run go from this start on, as the world's host asks (#8641); none, as the world's
    /// root says.
    pub paces: Option<sim::gaits::Paces>,
    /// The world's folder and the rule of its own its host asks for (#10895); none, a server that runs no such rule.
    pub addons: Option<crate::addons::Start>,
    /// The world's entry as its town took it, on dry ground (`Town::entry`): the main ground is the part that holds it.
    /// A creator's arrival place is judged from it when the set is made (#5006); none, never judged cut off.
    pub main_entry: Option<(Id, Vec3)>,
    /// Existing B15 recorded body catalogue and birth choices.
    pub wear: Option<Wearing>,
    /// The code hatches' modules the world ships (`<world>/hatches/*.wasm`, #3713): its forms' hatches run in them.
    pub hatches: Vec<Vec<u8>>,
    /// Called once, on the answers thread, with the reason when it ends because the log or the text store failed
    /// (nothing more can be answered): `worldd serve` ends the process with [`EXIT_DISK_FAILED`] there, so its
    /// supervisor restarts the world from its log rather than leave it ticking with no answers (#4134).
    pub halted: Option<Box<dyn FnOnce(String) + Send>>,
    /// The clock the sync thread paces its seals by ([`crate::SEAL_EVERY`]); `None` is the machine's. A test sets one.
    pub seal_clock: Option<crate::SealClock>,
}

/// The exit code of a world process whose log or text store failed ([`Config::halted`]).
pub const EXIT_DISK_FAILED: i32 = 87;

/// A world process's [`Config::halted`]: says `disk-failed` and the reason, then ends the process with
/// [`EXIT_DISK_FAILED`], so its supervisor starts the world again from its log. The line never holds up the exit
/// (#5634, [`crate::said`]).
pub fn exit_on_halt() -> Box<dyn FnOnce(String) + Send> {
    Box::new(|why| {
        crate::said::exit(
            EXIT_DISK_FAILED,
            vec![(crate::said::To::Err, format!("worldd: disk-failed: {why}"))],
        )
    })
}

#[derive(Clone)]
pub struct Wearing {
    pub catalogue: skills::wear::Catalogue,
    pub born: BTreeMap<Id, [u8; 32]>,
    /// A look each of these Souls' bodies is born wearing on the default body (`skills::wear::LOOK`): births.json's.
    /// A Soul paired with a look has the directory's first when it joins (#7561, `Clock::paired_looks`).
    pub looks: BTreeMap<Id, Vec<u8>>,
}

/// Where and how Souls' bodies are born (C3, #3367).
pub struct Join {
    /// The node bodies stand on (the open ground) and the entry's point there, µm: births ring round it.
    pub entry: (Id, Vec3),
    /// The body's family (its resources: legs, hands).
    pub family: Family,
    /// The body node's kind, by its full name as the world's header pins it.
    pub kind: Name,
    /// Births taken a tick, at most (K10's budget).
    pub per_tick: usize,
}

/// A Soul's join (C3): its first intent, whose words name its body.
pub const JOIN: &str = "life:join";

/// A join's look (#7565): the params its body is born wearing (field 33), checked as `life:look`'s parameter 1 is; a
/// join whose parameter 3 is not a look is refused `look.malformed`. The world puts a paired Soul's look here (or
/// births.json's) as it takes the join, so the join it records carries it and a replay of the recorded inputs births
/// the same body; a replayed world has no directory to tell a recorded look from one sent. One a Soul sends itself is
/// its own look at its join, as `life:look` would give it once born, and a paired look takes its place.
pub const JOIN_LOOK: u64 = 3;

/// A join's body (#11034): the content hash of the preset its body is born wearing (field 32); one that is not among
/// the world's bodies is refused `body-unknown`. The world puts it here as it does a look, for a Soul that comes back
/// in the body it left in ([`crate::worn`]). With both, the body is worn. One of no bytes: none, not even the one the
/// world has for this Soul (births.json's).
pub const JOIN_BODY: u64 = 4;

/// A Soul's leave (C3): its body retired.
pub const LEAVE: &str = "life:leave";

/// A Soul's saved words given to its body (W11b): a describe (V1b), its name parameter 1, its description 2.
pub const DESCRIBE: &str = "life:describe";

/// The key the directory's intents for `soul` are numbered under (W11b): not its agent's, so they never take one of
/// its sequences.
pub fn notice_key(soul: Id) -> Vec<u8> {
    let mut k = b"directory:".to_vec();
    k.extend(encode(&soul.to_value()).unwrap_or_default());
    k
}

/// The link from a body to its Soul (K10).
pub(super) const BODY_OF: &str = "souls:body-of";

/// A creator's question whose acts are being tried (#11555): who waits for the answer.
pub(super) struct Trying {
    pub(super) key: Vec<u8>,
    pub(super) sequence: u64,
    pub(super) actor: Actor,
    pub(super) waiters: Vec<Reply>,
    pub(super) stamps: Stamps,
}

/// The spots births try round `at`, by `entry`: rings 1 m apart from 1 m out, eight of them and then
/// [`sim::life::FAR_RINGS`] further (16 m in all).
pub(super) fn birth_ring(entry: Id, at: (Id, Vec3)) -> Ring {
    Ring {
        entries: BTreeMap::from([(entry, at)]),
        radius: 1_000_000,
        gap: 1_000_000,
        rings: 8,
    }
}

/// Rings tried one after another for a birth (#5006): the first ring's own spots are its tries, and every spot of the
/// rings after it a further place, tried once those are.
pub(super) struct Rings<'a>(pub(super) Vec<&'a Ring>);

impl Standing for Rings<'_> {
    fn spot(&self, entry: Id, i: u64) -> Option<(Id, Vec3)> {
        let (r, j) = self.at(i)?;
        r.spot(entry, j)
    }
    fn tries(&self) -> u64 {
        self.0.first().map_or(0, |r| r.tries())
    }
    fn beyond(&self) -> u64 {
        let all: u64 = self.0.iter().map(|r| r.tries() + r.beyond()).sum();
        all - self.tries()
    }
    fn faces(&self, entry: Id, i: u64) -> Option<Vec3> {
        let (r, j) = self.at(i)?;
        r.faces(entry, j)
    }
}

impl Rings<'_> {
    /// The ring that holds the `i`-th spot, and the spot's index on it.
    pub(super) fn at(&self, mut i: u64) -> Option<(&Ring, u64)> {
        for r in &self.0 {
            let n = r.tries() + r.beyond();
            if i < n {
                return Some((r, i));
            }
            i -= n;
        }
        None
    }
}

/// #5006: whether Souls born round a creator's arrival `place` could walk away, on `town` (the copy before the edit):
/// refused [`replica::arrival::CUT_OFF`] when its middle is on ground no walk from `from` (the world's entry, as the
/// served town took it: [`sim::walk::town::Town::entry`]) reaches, a walled pen; [`replica::arrival::NO_GROUND`] when
/// no spot births try round it is ground a Soul can stand on that a walk from `from` reaches. With no entry known, no
/// ground is cut off. `op` is the set's index in its batch.
pub(super) fn arrival_stands(
    copy: &Replica,
    town: &sim::walk::town::Town,
    from: Option<(Id, Vec3)>,
    (op, place): (usize, Id),
) -> Result<(), Refused> {
    let refused = |name: &'static str, detail: String| -> Result<(), Refused> {
        Err(Refused {
            op: Some(op),
            name,
            detail,
        })
    };
    let shown = replica::world_model::show(place);
    // A place the check took is one; with none here there is nothing to stand on to judge.
    let Some((ground, at)) = replica::arrival::point_of(copy.tree(), place) else {
        return Ok(());
    };
    let size = Size::Standard;
    let cut_off = |node: Id, p: Vec3| from.is_some_and(|f| town.cut_off(f, node, p, size));
    if cut_off(ground, at) {
        return refused(
            replica::arrival::CUT_OFF,
            format!("the middle of {shown} is on ground no walk from the world's entry reaches"),
        );
    }
    let ring = birth_ring(place, (ground, at));
    let surfaces = town.surfaces_for(size);
    let stands = (0..ring.tries() + ring.beyond())
        .map_while(|i| ring.spot(place, i))
        .any(|(node, p)| {
            // As a birth asks: placed first, and only then whether its ground is cut off.
            surfaces.and_then(|s| s.get(&node)).is_some_and(|s| {
                s.place_built(
                    place,
                    Frame { node, slot: None },
                    p,
                    Quat::IDENTITY,
                    Build::STANDARD,
                )
                .is_ok()
            }) && !cut_off(node, p)
        });
    if !stands {
        return refused(
            replica::arrival::NO_GROUND,
            format!(
                "no ground a Soul can stand on and walk from within 16 m of the middle of {shown}"
            ),
        );
    }
    Ok(())
}

/// The last set of the world's arrival in `edit` that names a place, with its index in the batch (#5006): none when
/// it sets none, or its last clears it.
pub(super) fn arrival_named(edit: &Edit) -> Option<(usize, Id)> {
    let (i, place) = edit
        .ops
        .iter()
        .enumerate()
        .filter_map(|(i, op)| match op {
            edit::Op::Set { field, to, .. } if *field == replica::arrival::F_ARRIVAL => {
                Some((i, replica::arrival::read(to).ok()?))
            }
            _ => None,
        })
        .next_back()?;
    Some((i, place?))
}

/// The births and the intents waiting for them (C3).
pub(super) struct Lives {
    pub(super) life: Life,
    pub(super) ring: Ring,
    pub(super) entry: Id,
    /// The entry as configured ([`Join::entry`]): when the ring round it on the open ground holds no free place, births
    /// try the floor that holds it ([`sim::walk::town::Town::entry_floor`]).
    pub(super) at: (Id, Vec3),
    pub(super) family: Family,
    pub(super) kind: Name,
    /// The ids of a leave's set-downs (their transfers).
    pub(super) mint: Minter,
    /// Intents of Souls whose body is not born yet, by Soul, in the order they came.
    pub(super) unborn: Vec<(Id, Vec<u8>, Reply, Stamps)>,
}

/// A record on the disk ([`Config::synced`]): its number in the log, its bytes, and whether it is the recorder's input
/// record (K12) rather than a tick's part.
pub struct Synced {
    pub record: u64,
    pub bytes: Vec<u8>,
    pub input: bool,
}

/// See [`Config::follow`]: what each appended record (its number and bytes) is handed to.
pub type Offer = Box<dyn FnMut(u64, Vec<u8>) + Send>;

/// Kinds a start defines in the world's history (#4954, [`Config::define`]), by pin.
pub type Definitions = Vec<Name>;

/// See [`Config::follow`].
pub type Follow = Box<dyn FnOnce(Durable) -> Offer + Send>;

#[cfg(any(test, debug_assertions))]
pub(super) type FormCommitHook = Box<dyn Fn(&Bodies) + Send>;

impl Config {
    /// Observe the installed live map in a debug test; absent from release builds.
    #[cfg(any(test, debug_assertions))]
    pub fn test_form_committed(&mut self, hook: impl Fn(&Bodies) + Send + 'static) {
        self.form_committed = Some(Box::new(hook));
    }

    /// A debug build's test rendezvous (#7760): `hook` is called with each part checked against the walkers' maps and
    /// whether it carries prepared maps (false for the off-surface fallback), before the result reaches the clock.
    /// Release builds have neither this setter
    /// nor the call.
    #[cfg(any(test, debug_assertions))]
    pub fn test_part_checked(
        &mut self,
        hook: impl Fn(&crate::assembly::Ready, bool) + Send + 'static,
    ) {
        self.part_checked = Some(Box::new(hook));
    }

    /// A debug build's test rendezvous (#8788): `hook` is called on the edit checker's thread once the place classes
    /// are judged again, before the clock is answered. Release builds have neither this setter nor the call.
    #[cfg(any(test, debug_assertions))]
    pub fn test_places_judged(&mut self, hook: impl Fn() + Send + 'static) {
        self.places_judged = Some(Box::new(hook));
    }

    /// A debug build's test of a plan that fails: `hook` is called on the edit checker's thread as each set-down is
    /// planned. Release builds have neither this setter nor the call.
    #[cfg(any(test, debug_assertions))]
    pub fn test_set_down_planned(&mut self, hook: impl Fn() + Send + 'static) {
        self.set_down_planned = Some(Box::new(hook));
    }

    /// A debug build's test of a check that fails (#10427): `hook` is called on the edit checker's thread with each
    /// job's name as it begins ("make", "held", "wear", "part Probe"). Release builds have neither this setter nor the
    /// call.
    #[cfg(any(test, debug_assertions))]
    pub fn test_check_begins(&mut self, hook: impl Fn(&str) + Send + 'static) {
        self.check_begins = Some(Box::new(hook));
    }

    /// A debug build's test of a crowded spot: a set-down is planned again at most `times` times.
    #[cfg(any(test, debug_assertions))]
    pub fn test_set_down_again(&mut self, times: u32) {
        self.set_down_again = times;
    }

    pub fn new(lineage: Scope, epoch: u64) -> Config {
        Config {
            #[cfg(test)]
            let_go: Arc::default(),
            #[cfg(test)]
            steps_held: Arc::default(),
            #[cfg(any(test, debug_assertions))]
            form_committed: None,
            #[cfg(any(test, debug_assertions))]
            part_checked: None,
            #[cfg(any(test, debug_assertions))]
            places_judged: None,
            #[cfg(any(test, debug_assertions))]
            set_down_planned: None,
            #[cfg(any(test, debug_assertions))]
            check_begins: None,
            set_down_again: SET_DOWN_AGAIN,
            lineage,
            epoch,
            tick: Duration::from_millis(50),
            deadline: 10_000_000,
            checkers: 2,
            arrivals: None,
            bodies: None,
            built_bodies: None,
            clock: None,
            lockstep: false,
            #[cfg(test)]
            hold_publish: None,
            #[cfg(test)]
            hold_check: Duration::ZERO,
            #[cfg(test)]
            at_approach: false,
            state_every: 1_000_000,
            checkpoints: None,
            first_checkpoint: None,
            restoring: None,
            views: false,
            audit: 64,
            audit_lines: AUDIT_LINES,
            gone_after: crate::away::GONE_AFTER,
            roots: None,
            measures: true,
            health: None,
            edits: None,
            creator: None,
            synced: None,
            synced_to: None,
            planner_wait: None,
            planned: BTreeMap::new(),
            late: BTreeMap::new(),
            build: String::new(),
            note: None,
            left_held: None,
            work: Arc::default(),
            batch_bytes: BATCH_BYTES,
            sky: None,
            sky_stand_in: false,
            define: Vec::new(),
            turn: None,
            served_activities: None,
            served: None,
            text: None,
            public_names: Arc::new(Default::default()),
            stocks: Arc::default(),
            no_reach: Arc::default(),
            place_classes: None,
            kept_ways: None,
            kept_edits: None,
            tries: None,
            library_words: Arc::default(),
            follow: None,
            rate: None,
            engine: None,
            laid: Arc::default(),
            judged: Arc::default(),
            join: None,
            paces: None,
            addons: None,
            main_entry: None,
            wear: None,
            hatches: Vec::new(),
            halted: None,
            seal_clock: None,
        }
    }
}
