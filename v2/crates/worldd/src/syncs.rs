//! Sync answers off the clock thread (Engine v2 C16, #3450). R5b's sync requests (`replica::sync::wire`) are answered
//! by a reader thread of their own, `sync`, never by the clock thread: an agent syncing a world of 30,000 records
//! once held the clock past K7's watchdog (`tick-stalled`).
//!
//! - **Its copy is kept the way K8's frozen copies are** (`sim::frozen`): a whole copy of the zone taken at start,
//!   before the clock runs, then each tick's parts handed over (a send, nothing copied) and applied on this thread.
//!   K8's published copies are shared and never sealed, so they cannot answer by hash; this copy is sealed here, on a
//!   hash request after a change (only what changed is hashed), and each node's record as last sealed is kept, with
//!   the records lately replaced, for a descent still under way (#1960; `replica::sync::Records`).
//! - **It seals at most once every [`SEAL_EVERY`]** (#1960): a tick's parts that arrive sooner after the last seal
//!   wait, unapplied, and a hashes request then answers from the last seal, at its version. It once sealed at every
//!   tick a follower asked after (up to 20 a second in a busy world), which shrank the window a replaced big record
//!   (Eden's ground, megabytes) is kept to under a second, shorter than a far client's descent: refused
//!   `sync-unknown-hash` at every follow. At most four seals a second, the big window lasts at least four seconds.
//! - **It holds only what is on the disk:** the answers thread hands over a tick's parts once the tick's records are
//!   durable, so an answer never shows a change before it is on the disk and goes to the asker at once.
//! - **A receipt's change is at most [`SEAL_EVERY`] away:** the parts are handed over before the tick's answers are
//!   sent, so a hashes request asked after a receipt either sees the receipt's change or answers at an older
//!   version, the last seal's, which the answer carries. Parts held then are applied at the first message this
//!   thread takes [`SEAL_EVERY`] after that seal, and the next hashes request seals them. A client whose copy ends
//!   behind the version its receipt (or an entry) named follows again ([`SEAL_EVERY`] later: the daemon's
//!   `FOLLOW_AGAIN_MS`, soul's `src/daemon/daemon.mjs`), and that follow sees the change.
//! - **What it works out for a Soul goes when the Soul has gone** (#10015): each Soul's redaction (its own hashes and
//!   records of what is kept from it) is held while the gateway says its client is here, and [`KEPT_FOR`] after it was
//!   last here or last asked. The gateway's own question about a Soul ([`wire::BODIES`], asked for a day after it was
//!   here) is not the Soul's: one gone has its redaction made for that answer and let go with it. Every answer is read through [`Withheld`], which is only made with the asker's redaction:
//!   one let go is made again first, whatever is asked, and an ask it cannot be made for is refused.
//!
//! Requests reach it from the [`crate::answers::Door`] directly, so they never wait in the clock thread's queue.

use crate::answers::Reply;
#[cfg(test)]
use crate::closed::MADE_MOST;
use crate::closed::{Closed, Redaction, Withhold, actor_of_key};
use crate::measures;
use crate::views::names::{self, PublicNames};
use replica::apply::Replica;
use replica::effects::Part;
use replica::effects::{Actor, Refusal};
use replica::encode::{Name, Value, decode, encode};
use replica::ids::{Hash, Id, Scope, Version};
use replica::sync::{self, Records, Served, Source, wire};
use replica::tree::Tree;
use sim::recorder::Input;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Arc;
use std::sync::mpsc::{Sender, channel};
use std::thread;
use std::time::{Duration, Instant};

/// The least time between two seals of the sync copy (#1960). Parts that arrive sooner wait; a hashes request answers
/// from the last seal. The client's `FOLLOW_AGAIN_MS` (soul's `src/daemon/daemon.mjs`) is the same.
pub const SEAL_EVERY: Duration = Duration::from_millis(250);
/// The clock the sync thread paces its seals by ([`SEAL_EVERY`]); none is the machine's. A test drives it to put a
/// request within or past `SEAL_EVERY` of a seal with no race against the machine's load.
pub type SealClock = Arc<dyn Fn() -> Instant + Send + Sync>;
/// How long a Soul's redaction is held after its client was last here and it last asked: far past a descent, and past a
/// client that signs in again.
pub(crate) const KEPT_FOR: Duration = Duration::from_secs(5 * 60);
/// How many seal times are kept: enough to age the small window ([`sync::SMALL_SEALS`]).
const SEAL_TIMES: usize = sync::SMALL_SEALS as usize + 1;

/// What the sync thread is handed.
pub(crate) enum ToSync {
    /// A durable tick's parts as stored, in order, read back on this thread, off the answers thread (#5707).
    Parts(Vec<Vec<u8>>),
    /// A sync request (its map, the request's number included) and where its answer goes.
    Ask(BTreeMap<u64, Value>, Reply),
    /// The gateway's word of whose clients are here ([`crate::away::Away::told`]).
    Presence(Input),
    /// How many redactions are held (tests).
    #[cfg(test)]
    Held(Sender<usize>),
}

/// Whose redactions are held: whose clients are here, by the gateway's word, and which Souls left or asked within
/// [`KEPT_FOR`].
#[derive(Default)]
struct Clients {
    /// Whether a gateway has named every Soul here since the start: until then nobody is known to have gone.
    known: bool,
    here: BTreeSet<Id>,
    last: BTreeMap<Id, Instant>,
}

impl Clients {
    fn told(&mut self, word: &Input, now: Instant) {
        let Input::Presence { here, away, whole } = word else {
            return;
        };
        let left: Vec<Id> = if *whole {
            self.known = true;
            std::mem::take(&mut self.here).into_iter().collect()
        } else {
            (away.iter().copied())
                .filter(|s| self.here.remove(s))
                .collect()
        };
        self.here.extend(here);
        self.last.extend(left.into_iter().map(|soul| (soul, now)));
    }

    /// An ask, which counts unless it is the gateway's own question ([`wire::BODIES`]): no client can ask that. (An older
    /// gateway reads the whole world for the same answer, by asks that look like the Soul's and hold its redaction.)
    fn asked(&mut self, ask: &BTreeMap<u64, Value>, now: Instant) {
        if let Some(Actor::Soul(soul)) = ask.get(&wire::ACTOR).and_then(actor_of_key)
            && !ask.contains_key(&wire::BODIES)
        {
            self.last.insert(soul, now);
        }
    }

    /// Lets go of every redaction but those of the Souls here or lately here or asking.
    fn let_go(&mut self, withhold: &mut Withhold, now: Instant) {
        (self.last).retain(|_, at| now.duration_since(*at) < KEPT_FOR);
        if self.known {
            withhold.keep(|soul| self.last.contains_key(soul) || self.here.contains(soul));
        }
        measures::SYNCS.redactions(withhold.held(), withhold.left_out().len());
    }
}

/// The map of a sync request (a frame with key [`wire::ASK`]), or none for any other frame (an intent).
pub(crate) fn ask_of(bytes: &[u8]) -> Option<BTreeMap<u64, Value>> {
    match decode(bytes).ok()?.value {
        Value::Map(m) if m.contains_key(&wire::ASK) => Some(m),
        _ => None,
    }
}

/// The public words of text reference `r` a sync answer carries beside its record: a library row's, the world's own
/// content (#4837, [`crate::stock`]), else the text store's for everyone (#3703).
pub(crate) fn public_words(
    library: &BTreeMap<Id, Vec<u8>>,
    text: &sim::text::Store,
    r: Id,
) -> Option<Vec<u8>> {
    library.get(&r).cloned().or_else(|| text.read(r, &[]).ok())
}

/// Starts the sync thread on `copy`, sealed, and the records its seal gave; answers carry the version `(lineage,
/// zone, epoch)` at the copy's sequence. It ends once every sender is dropped.
#[allow(clippy::too_many_arguments)]
pub(crate) fn start(
    mut copy: Replica,
    mut kept: Records,
    (lineage, zone, epoch): (Scope, Id, u64),
    public_names: Arc<PublicNames>,
    library_words: Arc<BTreeMap<Id, Vec<u8>>>,
    text: Arc<sim::text::Store>,
    closed: Closed,
    clock: Option<SealClock>,
) -> std::io::Result<Sender<ToSync>> {
    let (tx, rx) = channel();
    thread::Builder::new().name("sync".into()).spawn(move || {
        let mut unsealed = false;
        let mut withhold = Withhold::new(closed);
        withhold.seed(copy.tree());
        // Parts not yet applied (#1960), and when the copy was last sealed (none: not since start).
        let mut held: Vec<Arc<Part>> = Vec::new();
        let mut sealed_at: Option<Instant> = None;
        // When each recent seal was made: the age of the records' windows, for health.json.
        let mut seal_times: VecDeque<Instant> = VecDeque::new();
        let mut clients = Clients::default();
        for r in rx {
            // The seals' pace is this thread's, off the clock: no world state reads it (the wall-clock rule, K7, binds
            // the engine; v2/clippy.toml).
            #[allow(clippy::disallowed_methods)]
            let now = clock.as_ref().map_or_else(Instant::now, |c| c());
            if let ToSync::Parts(parts) = &r {
                for b in parts {
                    match Part::read(b) {
                        Ok(p) => held.push(Arc::new(p)),
                        Err(e) => {
                            // Counted in health.json: the copy is behind by this part from here on (#5707).
                            measures::SYNCS.unread_part();
                            eprintln!("worldd: the sync copy could not read a part back: {e}");
                        }
                    }
                }
            }
            if !held.is_empty() && sealed_at.is_none_or(|t| now.duration_since(t) >= SEAL_EVERY) {
                for p in held.drain(..) {
                    match copy.apply(&p) {
                        Ok(()) => {
                            unsealed = true;
                            withhold.applied(copy.tree(), &p);
                        }
                        Err(e) => eprintln!("worldd: the sync copy refused a part: {e}"),
                    }
                }
            }
            match &r {
                ToSync::Presence(word) => clients.told(word, now),
                // Before any is let go: never one whose Soul is asking.
                ToSync::Ask(ask, _) => clients.asked(ask, now),
                _ => {}
            }
            clients.let_go(&mut withhold, now);
            match r {
                ToSync::Parts(_) | ToSync::Presence(_) => {}
                #[cfg(test)]
                ToSync::Held(to) => {
                    let _ = to.send(withhold.held());
                }
                ToSync::Ask(mut ask, reply) => {
                    // Never the clock thread: a debug build panics there, a release build counts it.
                    sim::commit::off_clock();
                    let Some(n) = ask.remove(&wire::ASK) else {
                        continue;
                    };
                    let asker = ask.remove(&wire::ACTOR).and_then(|k| actor_of_key(&k));
                    let fresh = ask.contains_key(&wire::IDS) || ask.contains_key(&wire::BODIES);
                    // Parts are applied only SEAL_EVERY after the last seal, so this seals at most that often. A
                    // redaction is made of a sealed copy only.
                    if unsealed && (fresh || withhold.lacks(asker)) {
                        match copy.seal() {
                            Ok(sealed) => {
                                kept.keep(&sealed);
                                unsealed = false;
                                sealed_at = Some(now);
                                seal_times.push_back(now);
                                if seal_times.len() > SEAL_TIMES {
                                    seal_times.pop_front();
                                }
                                let w = kept.windows();
                                let age = |seals: u64| {
                                    usize::try_from(seals)
                                        .ok()
                                        .and_then(|k| seal_times.len().checked_sub(k + 1))
                                        .and_then(|k| seal_times.get(k))
                                        .map_or(0, |t| now.duration_since(*t).as_millis())
                                };
                                measures::SYNCS.sealed(w.small, age(w.small), w.big, age(w.big));
                            }
                            Err(e) => eprintln!("worldd: the sync copy was not sealed: {e}"),
                        }
                    }
                    let at = Version {
                        lineage,
                        zone,
                        epoch,
                        sequence: copy.version(),
                    }
                    .to_value();
                    let place = copy.header().zone;
                    let version = copy.version();
                    let tree = copy.tree();
                    let served = Served {
                        tree,
                        records: &kept,
                    };
                    // Made anew when the copy was just sealed (a hashes request), and kept for the records asked
                    // after it.
                    let src = Withheld::of(&mut withhold, served, version, asker, fresh);
                    let mut a = match src {
                        Ok(mut src) if ask.contains_key(&wire::BODIES) => bodies(&mut src, at),
                        Ok(mut src) => sync::answer(&mut src, &[place], &ask, at),
                        Err(e) => refused(&e),
                    };
                    // One made only for the gateway's question goes with its answer.
                    clients.let_go(&mut withhold, now);
                    if matches!(a.get(&wire::REFUSED), Some(Value::Text(t)) if t.as_str() == "sync-unknown-hash")
                    {
                        measures::SYNCS.unknown_hash();
                    }
                    a.insert(wire::ASK, n);
                    names::attach(&mut a, &public_names);
                    // #3703: the public words of the text references these records hold.
                    // #11111: and those of the file the world was opened from.
                    names::attach_words(&mut a, &|r| {
                        public_words(&library_words, &text, r)
                            .or_else(|| names::given_words(&public_names, r))
                    });
                    if let Ok(frame) = encode(&Value::Map(a)) {
                        let _ = reply.send(frame);
                    }
                }
            }
        }
    })?;
    Ok(tx)
}

use withheld::Withheld;

/// [`Withheld`] in a module of its own, so that [`Withheld::of`] is the only way to one.
mod withheld {
    use super::{Actor, Hash, Id, Redaction, Refusal, Served, Source, Tree, Withhold};

    /// The world's records for one asker (#3915): a record under a closed container the asker may not see into is
    /// answered with empty bytes, as a node not granted is in a hashes answer, so its copy never holds it.
    pub(super) struct Withheld<'a> {
        served: Served<'a>,
        withhold: &'a Withhold,
        redaction: Option<&'a Redaction>,
        asker: Option<Actor>,
    }

    impl<'a> Withheld<'a> {
        /// `served` as `asker` may read it, its redaction made first when it has none, and once a `version` when
        /// `fresh`. Refused when it cannot be made: the asker is told nothing, and asks again.
        pub(super) fn of(
            withhold: &'a mut Withhold,
            served: Served<'a>,
            version: u64,
            asker: Option<Actor>,
            fresh: bool,
        ) -> Result<Withheld<'a>, Refusal> {
            let mut from = Served {
                tree: served.tree,
                records: served.records,
            };
            let mut read = |h: &[u8]| from.records(&[h.to_vec()]).ok().and_then(|mut v| v.pop());
            withhold.prepare(served.tree, version, asker, fresh, &mut read)?;
            let withhold: &'a Withhold = withhold;
            Ok(Withheld {
                redaction: withhold.redaction(asker)?,
                served,
                withhold,
                asker,
            })
        }

        pub(super) fn tree(&self) -> &'a Tree {
            self.served.tree
        }

        pub(super) fn asker(&self) -> Option<Actor> {
            self.asker
        }
    }

    impl Source for Withheld<'_> {
        fn hashes(&mut self, ids: &[Id]) -> Result<Vec<Option<Hash>>, Refusal> {
            let tree: &Tree = self.served.tree;
            let mut hs = self.served.hashes(ids)?;
            for (h, id) in hs.iter_mut().zip(ids) {
                if self.withhold.withheld(tree, self.asker, *id) {
                    *h = None;
                } else if let Some(r) = self.redaction.and_then(|r| r.hash(*id)) {
                    *h = Some(r);
                }
            }
            Ok(hs)
        }

        fn records(&mut self, hashes: &[Vec<u8>]) -> Result<Vec<Vec<u8>>, Refusal> {
            let tree: &Tree = self.served.tree;
            hashes
                .iter()
                .map(|h| {
                    // A record rewritten for an asker is served from those made; the real one it replaces never is.
                    if let Some(b) = self.withhold.made(tree, self.asker, h) {
                        return Ok(b);
                    }
                    if self.redaction.is_some_and(|r| r.replaced(h)) {
                        return Ok(Vec::new());
                    }
                    let r = self
                        .served
                        .records(std::slice::from_ref(h))?
                        .pop()
                        .unwrap_or_default();
                    Ok(if self.withhold.withholds_record(tree, self.asker, &r) {
                        Vec::new()
                    } else {
                        r
                    })
                })
                .collect()
        }
    }
}

/// A sync request's refusal by name.
fn refused(e: &Refusal) -> BTreeMap<u64, Value> {
    let name = Name::new(e.name).unwrap_or_else(|| unreachable!("a refusal's name"));
    BTreeMap::from([(wire::REFUSED, Value::Text(name))])
}

/// #9509: the answer to [`wire::BODIES`] at version `now`: the asking Soul's bodies, found by the tree's index of links,
/// each as the asker may read it. Which of them proves anything is the gateway's to judge. A creator, or a question
/// with no actor, has none.
fn bodies(src: &mut Withheld, now: Value) -> BTreeMap<u64, Value> {
    let tree = src.tree();
    let ids: BTreeSet<Id> = match src.asker() {
        Some(Actor::Soul(soul)) => (tree.links_at(soul).iter())
            .filter(|e| replica::world_model::plain(tree.ty(e).as_str()) == "souls:body-of")
            .map(|e| e.other)
            .collect(),
        _ => BTreeSet::new(),
    };
    let ids: Vec<Id> = ids.into_iter().collect();
    let read = src.hashes(&ids).and_then(|hs| {
        let hs: Vec<_> = hs.into_iter().flatten().map(Hash::to_bytes).collect();
        src.records(&hs)
    });
    match read {
        Ok(records) => {
            let given = records.into_iter().filter(|r| !r.is_empty());
            let given = given.map(Value::Bytes).collect();
            BTreeMap::from([(1, now), (wire::BODIES, Value::Array(given))])
        }
        Err(e) => refused(&e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use replica::rules::json::parse;
    use replica::world_model::plain;

    /// A test world whose building is a closed kind (creator only), sealed, and the records its seal gave.
    fn world() -> (Tree, Records, Withhold, Id) {
        world_of(0, false)
    }

    /// [`world`] with `things` small things besides, its child lists chunked or not (`Tree::chunk_children`).
    fn world_of(things: usize, chunked: bool) -> (Tree, Records, Withhold, Id) {
        let generated = testworld::generate(1, things).expect("the synthetic world");
        let mut im = import_eden::load(&generated.text).expect("the imported world");
        let building = im.nodes["building"];
        let kind = plain(
            im.tree
                .node(im.tree.handle(building).unwrap())
                .unwrap()
                .kind()
                .as_str(),
        )
        .to_owned();
        im.tree.chunk_children(chunked);
        let sealed = im.tree.seal().expect("sealed");
        let mut kept = Records::default();
        kept.keep(&sealed);
        let entry =
            parse(r#"{"closed": {"audience": {"rule": "creator"}, "fields": []}}"#).unwrap();
        (
            im.tree,
            kept,
            Withhold::new(Closed::of(&[(kind, entry)])),
            building,
        )
    }

    /// What `asker` reads of `tree`, its redaction made as the sync thread makes it.
    fn withheld<'a>(
        tree: &'a Tree,
        records: &'a Records,
        w: &'a mut Withhold,
        version: u64,
        asker: Option<Actor>,
        fresh: bool,
    ) -> Withheld<'a> {
        Withheld::of(w, Served { tree, records }, version, asker, fresh).expect("a redaction")
    }

    fn sync_as(tree: &Tree, kept: &Records, w: &mut Withhold, asker: Option<Actor>) -> sync::Copy {
        let mut copy = sync::Copy::default();
        sync_into(tree, kept, w, asker, &mut copy);
        copy
    }

    /// One sync of `copy` as `asker`, from the root: what it took.
    fn sync_into(
        tree: &Tree,
        kept: &Records,
        w: &mut Withhold,
        asker: Option<Actor>,
        copy: &mut sync::Copy,
    ) -> sync::Synced {
        let mut src = withheld(tree, kept, w, 1, asker, true);
        let root = tree.node(tree.root()).unwrap().id();
        copy.sync(&[root], &mut src).expect("the sync finishes")
    }

    /// A test world with no closed kind and a thing whose kind keeps one of its fields to its owner, sealed: the world,
    /// what its seal gave, the kinds, the thing and the field.
    fn keeping() -> (Tree, replica::tree::Sealed, Closed, Id, u64) {
        let generated = testworld::generate(1, 0).expect("the synthetic world");
        let mut im = import_eden::load(&generated.text).expect("the imported world");
        let mut todo = vec![im.tree.root()];
        let mut found = None;
        while let Some(h) = todo.pop() {
            todo.extend(im.tree.children(h).unwrap_or_default());
            let n = im.tree.node(h).unwrap();
            if let Some(field) = n.fields().keys().next().filter(|_| h != im.tree.root()) {
                found = Some((n.id(), plain(n.kind().as_str()).to_owned(), *field));
                break;
            }
        }
        let (thing, kind, field) = found.expect("a thing with a field");
        let sealed = im.tree.seal().expect("sealed");
        let entry = parse(&format!(
            r#"{{"state": {{"kept": {{"n": {field}, "audience": {{"rule": "owner"}}}}}}}}"#
        ))
        .unwrap();
        (im.tree, sealed, Closed::of(&[(kind, entry)]), thing, field)
    }

    #[test]
    /// A field its kind keeps to some, in a world with no closed kind: the copy of a Soul the rule does not name, and
    /// of an asker with no name, holds the thing's record without the field (never no record of the thing), whole
    /// under the hashes it was told, and asks for nothing at its next sync; the creator's holds the field.
    fn a_copy_holds_a_things_record_without_a_kept_field() {
        let (tree, sealed, closed, thing, field) = keeping();
        let mut kept = Records::default();
        kept.keep(&sealed);
        let mut w = Withhold::new(closed);
        // Whether a copy has a record of the thing, and whether one of them holds the field.
        let read = |copy: &sync::Copy| {
            let (mut any, mut has) = (false, false);
            for h in copy.reach().expect("the copy's records") {
                let Some(Ok(Value::Map(m))) = copy
                    .record(&h)
                    .map(|r| replica::encode::decode(r).map(|d| d.value))
                else {
                    continue;
                };
                if m.get(&1).and_then(|v| replica::effects::read_id(v).ok()) != Some(thing) {
                    continue;
                }
                any = true;
                has |= matches!(m.get(&6), Some(Value::Map(f)) if f.contains_key(&field));
            }
            (any, has)
        };
        let soul = Some(Actor::Soul(Id::new(Scope([9; 16]), 1).unwrap()));
        let creator = Some(Actor::Creator(Id::new(Scope([9; 16]), 2).unwrap()));
        assert_eq!(read(&sync_as(&tree, &kept, &mut w, creator)), (true, true));
        for asker in [soul, None] {
            let mut copy = sync_as(&tree, &kept, &mut w, asker);
            assert_eq!(read(&copy), (true, false));
            // Every hash the copy was told it has the record of (a record is checked against the hash it was asked
            // by as it is taken), so the next sync of a world that has not changed asks for nothing.
            let reached = copy.reach().expect("the copy's records");
            assert!(reached.iter().all(|h| copy.record(h).is_some()));
            let again = sync_into(&tree, &kept, &mut w, asker, &mut copy);
            assert_eq!(
                (again.changed, again.fetched),
                (0, 0),
                "nothing asked again"
            );
        }
    }

    /// One Soul's asks of a sync thread over [`keeping`]'s world, whose clock is the test's.
    struct Asks {
        to: Sender<ToSync>,
        passed: Arc<std::sync::atomic::AtomicU64>,
        soul: Id,
        root: Id,
    }

    impl Asks {
        #[allow(clippy::disallowed_methods)] // the test's clock starts at the machine's now, off the world's clock
        fn of(tree: Tree, kept: Records, closed: Closed) -> Asks {
            use std::sync::atomic::{AtomicU64, Ordering};
            let root = tree.node(tree.root()).unwrap().id();
            let mut header = replica::effects::Header::read(
                &replica::effects::fixture_bytes(replica::effects::FIXTURE_HEADER).unwrap(),
            )
            .unwrap();
            header.zone = root;
            let (from, passed) = (Instant::now(), Arc::new(AtomicU64::new(0)));
            let clock = Arc::clone(&passed);
            let to = start(
                Replica::restored(header, tree, 1),
                kept,
                (Scope([3; 16]), root, 1),
                Arc::default(),
                Arc::default(),
                Arc::new(crate::words::in_memory(Scope([3; 16])).unwrap()),
                closed,
                Some(Arc::new(move || {
                    from + Duration::from_secs(clock.load(Ordering::SeqCst))
                })),
            )
            .unwrap();
            let soul = Id::new(Scope([9; 16]), 1).unwrap();
            Asks {
                to,
                passed,
                soul,
                root,
            }
        }

        /// Time passes, once the thread has taken all it was sent before.
        fn pass(&self, d: Duration) {
            self.held();
            (self.passed).fetch_add(d.as_secs(), std::sync::atomic::Ordering::SeqCst);
        }

        /// The gateway's word: the Soul's client is here, or nobody's is.
        fn present(&self, here: bool) {
            let here = here.then_some(self.soul).into_iter().collect();
            let word = Input::Presence {
                here,
                away: Vec::new(),
                whole: true,
            };
            self.to.send(ToSync::Presence(word)).unwrap();
        }

        /// How many redactions the thread holds.
        fn held(&self) -> usize {
            let (to, held) = channel();
            self.to.send(ToSync::Held(to)).unwrap();
            held.recv().unwrap()
        }

        /// The Soul has gone, and its redaction with it.
        fn go(&self) {
            self.present(false);
            self.pass(KEPT_FOR);
            assert_eq!(self.held(), 0, "let go");
        }

        fn ask(&self, (key, what): (u64, Value)) -> BTreeMap<u64, Value> {
            let actor = [(1, Value::Uint(1)), (2, self.soul.to_value())];
            let actor = encode(&Value::Map(actor.into())).unwrap();
            let ask = BTreeMap::from([
                (wire::ASK, Value::Uint(1)),
                (wire::ACTOR, Value::Bytes(actor)),
                (key, what),
            ]);
            let (reply, answer) = channel();
            self.to.send(ToSync::Ask(ask, reply)).unwrap();
            match decode(&answer.recv().unwrap()).unwrap().value {
                Value::Map(m) => m,
                v => panic!("not an answer: {v:?}"),
            }
        }

        fn hashes(&self) -> Vec<Option<Vec<u8>>> {
            match self
                .ask((wire::IDS, Value::Array(vec![])))
                .remove(&wire::IDS)
            {
                Some(Value::Array(hs)) => (hs.into_iter())
                    .map(|h| match h {
                        Value::Bytes(b) => Some(b).filter(|b| !b.is_empty()),
                        h => panic!("not a hash: {h:?}"),
                    })
                    .collect(),
                hs => panic!("no hashes: {hs:?}"),
            }
        }

        fn records(&self, hashes: &[Vec<u8>]) -> Vec<Vec<u8>> {
            let mut a = self.ask(records_of(hashes));
            let Some(Value::Array(rs)) = a.remove(&wire::RECORDS) else {
                panic!("no records: {a:?}")
            };
            (rs.into_iter())
                .map(|r| match r {
                    Value::Bytes(b) => b,
                    r => panic!("not a record: {r:?}"),
                })
                .collect()
        }

        /// The rest of a sync of `copy`, a few records at a time.
        fn descend(&self, copy: &mut sync::Copy, mut half: sync::Descent) {
            loop {
                let asked = copy.ask(&mut half, 8);
                if asked.is_empty() {
                    break;
                }
                let got = self.records(&asked);
                copy.take(&mut half, &asked, got).unwrap();
            }
            copy.finish(half).expect("the sync finishes");
        }
    }

    fn records_of(hashes: &[Vec<u8>]) -> (u64, Value) {
        let hashes = hashes.iter().map(|h| Value::Bytes(h.clone())).collect();
        (wire::RECORDS, Value::Array(hashes))
    }

    /// The fields of `thing` in a record, if it is one of its.
    fn fields_in(record: &[u8], thing: Id) -> Option<Vec<u64>> {
        let Value::Map(m) = decode(record).ok()?.value else {
            return None;
        };
        let id = m.get(&1).and_then(|v| replica::effects::read_id(v).ok())?;
        (id == thing).then(|| match m.get(&6) {
            Some(Value::Map(f)) => f.keys().copied().collect(),
            _ => Vec::new(),
        })
    }

    /// #10015: what was worked out for a Soul goes when it has gone, and is made again before anything is read for it:
    /// each kind of ask, the first of the Soul come back, is answered as before it went, and none tells it more. So is
    /// one in the very moment its redaction would go or has just gone, and a sync begun before it went.
    #[test]
    fn a_soul_that_comes_back_is_answered_as_before_it_went() {
        let (tree, sealed, closed, thing, field) = keeping();
        let mut kept = Records::default();
        kept.keep(&sealed);
        let real = (tree.node(tree.handle(thing).unwrap()).unwrap())
            .sealed()
            .unwrap()
            .to_bytes();
        let has = fields_in(&kept_record(&kept, &tree, &real), thing).expect("the thing's record");
        assert!(has.contains(&field), "the world's own record has the field");
        let soul = Asks::of(tree, kept, closed);
        soul.present(true);
        let mut copy = sync::Copy::default();
        let half = copy.compare(&[soul.root], soul.hashes());
        soul.descend(&mut copy, half);
        // Its own record of the thing, by the hash it was told.
        let told = (copy.reach().unwrap().into_iter())
            .find(|h| copy.record(h).and_then(|r| fields_in(r, thing)).is_some())
            .expect("the thing's record in the copy");
        let without: Vec<u64> = has.into_iter().filter(|f| *f != field).collect();
        assert_eq!(fields_in(copy.record(&told).unwrap(), thing), Some(without));
        assert_eq!(
            soul.records(std::slice::from_ref(&real)),
            [Vec::<u8>::new()],
            "withheld"
        );

        let asks = [
            (
                "the real record alone",
                records_of(std::slice::from_ref(&real)),
            ),
            (
                "its own record alone",
                records_of(std::slice::from_ref(&told)),
            ),
            ("both", records_of(&[real, told])),
            ("the hashes", (wire::IDS, Value::Array(vec![]))),
            ("the bodies", (wire::BODIES, Value::Uint(1))),
        ];
        for (what, ask) in asks {
            let before = soul.ask(ask.clone());
            assert!(!before.contains_key(&wire::REFUSED), "{what}: {before:?}");
            soul.go();
            assert_eq!(soul.ask(ask.clone()), before, "{what}, once let go");
            // For the gateway's own question it was made for that answer alone.
            let kept = usize::from(what != "the bodies");
            assert_eq!(soul.held(), kept, "{what}: made again");
            // At the moment it would go: the ask itself is the first the thread hears then.
            soul.present(false);
            soul.pass(KEPT_FOR);
            assert_eq!(soul.ask(ask), before, "{what}, as it would go");
            soul.present(true);
        }

        // A sync begun, the Soul gone past its time, and the rest asked for when it is back.
        let mut late = sync::Copy::default();
        let half = late.compare(&[soul.root], soul.hashes());
        soul.go();
        soul.present(true);
        soul.descend(&mut late, half);
        let all = |c: &sync::Copy| -> Vec<(Vec<u8>, Option<Vec<u8>>)> {
            let hashes = c.reach().unwrap().into_iter();
            let read = |h: Vec<u8>| (c.record(&h).map(<[u8]>::to_vec), h);
            hashes.map(read).map(|(r, h)| (h, r)).collect()
        };
        assert_eq!(all(&late), all(&copy));
    }

    /// #10015: a Soul's redaction is held while its client is here, however long it asks nothing, and [`KEPT_FOR`] after
    /// it left or, never said to be here, last asked. In a world no gateway tells, nobody's goes.
    #[test]
    fn a_souls_redaction_goes_once_it_has_gone_and_not_before() {
        let (tree, sealed, closed, ..) = keeping();
        let mut kept = Records::default();
        kept.keep(&sealed);
        let soul = Asks::of(tree, kept, closed);
        let short = KEPT_FOR - Duration::from_secs(1);
        soul.hashes();
        soul.pass(10 * KEPT_FOR);
        assert_eq!(soul.held(), 1, "no gateway has said who is here");
        soul.present(true);
        soul.pass(10 * KEPT_FOR);
        assert_eq!(soul.held(), 1, "its client is here");
        soul.present(false);
        soul.pass(short);
        assert_eq!(soul.held(), 1, "it left a moment ago");
        soul.present(true);
        soul.present(false);
        soul.pass(short);
        assert_eq!(soul.held(), 1, "it was back a moment ago");
        soul.hashes();
        soul.pass(short);
        assert_eq!(soul.held(), 1, "it asked a moment ago");
        soul.pass(Duration::from_secs(1));
        assert_eq!(soul.held(), 0, "gone");
    }

    /// #10015: for a day after a Soul was here the gateway goes on asking whose body is its ([`wire::BODIES`]). That is
    /// not the Soul asking: it neither holds the redaction nor leaves one behind, however many Souls have gone.
    #[test]
    fn the_gateways_question_holds_no_redaction_of_a_soul_that_has_gone() {
        let (tree, sealed, closed, ..) = keeping();
        let mut kept = Records::default();
        kept.keep(&sealed);
        let mut soul = Asks::of(tree, kept, closed);
        let question = || (wire::BODIES, Value::Uint(1));
        soul.ask(question());
        assert_eq!(soul.held(), 1, "no gateway has said who is here");
        soul.present(false);
        assert_eq!(soul.held(), 0, "never here, and never asked itself");
        // Asked about all the time it is here, and all the time after it left.
        soul.present(true);
        let told = soul.ask(question());
        for here in [true, false] {
            soul.present(here);
            for minute in 1..=10 {
                soul.pass(KEPT_FOR / 5);
                assert_eq!(soul.ask(question()), told, "here {here}, minute {minute}");
                let held = usize::from(here || minute < 5);
                assert_eq!(soul.held(), held, "here {here}, minute {minute}");
            }
        }
        // Its own ask holds it, whatever the gateway asks after.
        soul.hashes();
        soul.ask(question());
        assert_eq!(soul.held(), 1, "it asked a moment ago");
        for n in 2..10 {
            soul.soul = Id::new(Scope([9; 16]), n).unwrap();
            assert!(!soul.ask(question()).contains_key(&wire::REFUSED));
            assert_eq!(soul.held(), 1, "the first's alone, none of Soul {n}");
        }
    }

    /// #10015: a Soul whose redaction cannot be made is told nothing, whatever it asks, and is answered once it can be.
    #[test]
    fn a_soul_whose_redaction_cannot_be_made_is_refused() {
        let (tree, sealed, closed, thing, _) = keeping();
        // Only the thing's own record is held, none of what is above it.
        let (hash, real) = (sealed.nodes.iter().zip(&sealed.ids))
            .find(|(_, id)| **id == (thing, 0))
            .map(|((h, r), _)| (h.to_bytes(), r.clone()))
            .expect("the thing's record");
        let mut part = Records::default();
        part.extend([(hash.as_slice(), real.as_slice())]);
        let mut kept = Records::default();
        kept.keep(&sealed);
        let mut w = Withhold::new(closed.clone());
        let asker = Some(Actor::Soul(Id::new(Scope([9; 16]), 1).unwrap()));
        for fresh in [true, false] {
            let served = Served {
                tree: &tree,
                records: &part,
            };
            assert!(Withheld::of(&mut w, served, 1, asker, fresh).is_err());
            assert!(w.redaction(asker).is_err(), "never none for one it lacks");
            assert_eq!(w.held(), 0, "nothing is kept of it");
        }
        let ask = [hash];
        let read = withheld(&tree, &kept, &mut w, 1, asker, false).records(&ask);
        assert_eq!(read.unwrap(), [Vec::<u8>::new()], "asked again, withheld");

        let soul = Asks::of(tree, part, closed);
        let asks = [
            records_of(&ask),
            (wire::IDS, Value::Array(vec![])),
            (wire::BODIES, Value::Uint(1)),
        ];
        for ask in asks {
            let name = Value::Text(Name::new("sync-not-sealed").unwrap());
            let mut a = soul.ask(ask);
            a.remove(&wire::ASK);
            assert_eq!(a, BTreeMap::from([(wire::REFUSED, name)]));
        }
        assert_eq!(soul.held(), 0);
    }

    #[test]
    /// #3915: a Soul outside a closed container's audience syncs a copy that holds neither the container's children
    /// nor their hashes (the container's record and its ancestors' are rewritten for it, and check); the creator's
    /// copy holds them. A store of past records filled past its bound never fails the Soul's current sync.
    fn a_souls_redacted_sync_holds_after_the_past_store_is_filled() {
        let (tree, kept, mut w, building) = world();
        let kids: Vec<Vec<u8>> = tree
            .children(tree.handle(building).unwrap())
            .unwrap()
            .iter()
            .filter_map(|&h| tree.node(h)?.sealed())
            .map(|h| h.to_bytes())
            .collect();
        assert!(!kids.is_empty(), "the building holds floors");
        let real = tree
            .node(tree.handle(building).unwrap())
            .unwrap()
            .sealed()
            .unwrap()
            .to_bytes();
        let soul = Some(Actor::Soul(Id::new(Scope([9; 16]), 1).unwrap()));
        let copy = sync_as(&tree, &kept, &mut w, soul);
        for k in &kids {
            assert!(
                copy.record(k).is_none(),
                "a withheld child is not in the Soul's copy"
            );
        }
        assert!(
            copy.record(&real).is_none(),
            "nor the building's real record, which names them"
        );
        // The store of past records, filled past its bound: the Soul's current redaction is untouched.
        w.fill_past(MADE_MOST + 10);
        let again = sync_as(&tree, &kept, &mut w, soul);
        assert_eq!(again.roots(), copy.roots(), "the same redacted copy");
        let creator = Some(Actor::Creator(Id::new(Scope([9; 16]), 2).unwrap()));
        let full = sync_as(&tree, &kept, &mut w, creator);
        for k in &kids {
            assert!(
                full.record(k).is_some(),
                "the creator's copy holds the building's children"
            );
        }
    }

    /// #8109: Souls from whom the same is kept read one redaction, made once a version; one who put a thing in the
    /// container has its own. Each reads what it would alone, and one whose copy is of the version before still gets the
    /// records its hashes named, though another Soul reads them too.
    #[test]
    fn souls_from_whom_the_same_is_kept_read_one_redaction() {
        use replica::effects::{Body, Cause, Change, ChangeRec, Effect, Envelope, Part, Rest};
        use replica::world_model::{Audience, End};
        let generated = testworld::generate(1, 8).expect("the synthetic world");
        let mut im = import_eden::load(&generated.text).expect("the imported world");
        let building = im.nodes["building"];
        let root = im.tree.node(im.tree.root()).unwrap().id();
        let header = import_eden::header(root, &im.rules).unwrap();
        let b = im.tree.handle(building).unwrap();
        let kind = plain(im.tree.node(b).unwrap().kind().as_str()).to_owned();
        let floor = im.tree.node(im.tree.children(b).unwrap()[0]).unwrap().id();
        let ground = im.tree.node(b).unwrap().parent().unwrap();
        let open = (im.tree.children(im.tree.handle(ground).unwrap()).unwrap())
            .iter()
            .map(|h| im.tree.node(*h).unwrap().id())
            .find(|id| *id != building)
            .expect("a thing in the open");
        let mut tree = im.tree;
        let mut kept = Records::default();
        kept.keep(&tree.seal().expect("sealed"));
        let entry =
            parse(r#"{"closed": {"audience": {"rule": "creator"}, "fields": []}}"#).unwrap();
        let of = || Withhold::new(Closed::of(&[(kind.clone(), entry.clone())]));
        let soul = |n| Id::new(Scope([9; 16]), n).unwrap();
        let asker = |n| Some(Actor::Soul(soul(n)));
        let mut w = of();
        w.put_in(floor, building, soul(3));
        let hash = |tree: &Tree, kept: &Records, w: &mut Withhold, n, version| {
            let mut src = withheld(tree, kept, w, version, asker(n), true);
            src.hashes(&[root]).unwrap()[0].unwrap().to_bytes()
        };
        let first: Vec<_> = [1, 2, 3].map(|n| hash(&tree, &kept, &mut w, n, 1)).into();
        assert_eq!(w.made_now(), 2, "one for the first two, one for the third");
        assert_eq!(first[0], first[1]);
        assert_ne!(first[0], first[2]);
        for n in [1, 2, 3] {
            let mut alone = of();
            alone.put_in(floor, building, soul(3));
            assert_eq!(
                hash(&tree, &kept, &mut alone, n, 1),
                first[n as usize - 1],
                "what Soul {n} reads alone"
            );
        }
        // The world goes on, and the first alone asks for it: the second still reads the version before.
        let link = Change::Link {
            link: Id::new(root.scope(), 8_109_001).unwrap(),
            ty: Name::new("eden:tag").unwrap(),
            ends: [open, ground],
            owner: End::First,
            audience: Audience::Everyone,
        };
        let envelope = Envelope {
            sequence: tree.next(),
            at: 0,
            cause: Cause::World,
            actor: Actor::World,
            audience: Audience::Everyone,
            node: open,
        };
        let change = ChangeRec {
            change: link,
            rest: Rest::new(),
        };
        let effect = Effect {
            envelope,
            body: Body::Changes(vec![change]),
            events: None,
            rest: Rest::new(),
        };
        let part = Value::Map(BTreeMap::from([
            (1, Value::Bytes(header.hash().to_bytes())),
            (2, Value::Array(vec![effect.to_value()])),
        ]));
        let part = Part::read(&encode(&part).unwrap()).unwrap();
        tree.apply(&header, &part).expect("applied");
        kept.keep(&tree.seal().expect("sealed"));
        let next = hash(&tree, &kept, &mut w, 1, 2);
        assert_ne!(next, first[0], "the world changed");
        for (n, h) in [(1, &first[0]), (2, &first[1]), (1, &next)] {
            let mut src = withheld(&tree, &kept, &mut w, 2, asker(n), false);
            let got = src.records(std::slice::from_ref(h)).unwrap();
            assert!(!got[0].is_empty(), "Soul {n}'s record of the world");
        }
        assert_eq!(hash(&tree, &kept, &mut w, 2, 2), next);
        assert_eq!(w.made_now(), 1, "the second reads the first's");
    }

    /// #6675: past `tree::CHUNK` children a node lists its chunks' records, so a closed container among many things
    /// on the ground is named by a chunk, not by the ground's record: the chunk is rewritten for the Soul too, and its
    /// copy holds none of the container's children, nor the real chunk that names the container's real record.
    #[test]
    fn a_closed_container_among_many_siblings_is_redacted_through_its_chunk() {
        use replica::encode::decode;
        use replica::tree::CHUNK;
        let (tree, kept, mut w, building) = world_of(4 * CHUNK, true);
        let b = tree.handle(building).unwrap();
        let ground = tree
            .handle(tree.node(b).unwrap().parent().unwrap())
            .unwrap();
        assert!(
            tree.children(ground).unwrap().len() > CHUNK,
            "a ground past one chunk"
        );
        let sealed = |h| tree.node(h).unwrap().sealed().unwrap().to_bytes();
        let real_ground = sealed(ground);
        let Value::Map(m) = decode(&kept_record(&kept, &tree, &real_ground))
            .unwrap()
            .value
        else {
            unreachable!("a record is a map")
        };
        let Some(Value::Array(chunks)) = m.get(&10) else {
            unreachable!("the ground lists its chunks")
        };
        assert!(
            chunks.len() <= CHUNK,
            "the ground lists its chunks, not its children"
        );
        let kids: Vec<Vec<u8>> = tree
            .children(b)
            .unwrap()
            .iter()
            .filter_map(|&h| tree.node(h)?.sealed())
            .map(|h| h.to_bytes())
            .collect();
        assert!(!kids.is_empty(), "the building holds floors");
        let soul = Some(Actor::Soul(Id::new(Scope([9; 16]), 1).unwrap()));
        let copy = sync_as(&tree, &kept, &mut w, soul);
        for k in &kids {
            assert!(
                copy.record(k).is_none(),
                "a withheld child is not in the Soul's copy"
            );
        }
        assert!(
            copy.record(&sealed(b)).is_none(),
            "nor the building's real record"
        );
        assert!(
            copy.record(&real_ground).is_none(),
            "nor the ground's real record"
        );
        for c in chunks {
            let Value::Bytes(c) = c else {
                unreachable!("a chunk's hash")
            };
            let held = kept_record(&kept, &tree, c);
            if held.windows(32).any(|x| x == &sealed(b)[2..]) {
                assert!(
                    copy.record(c).is_none(),
                    "nor the real chunk naming the building"
                );
            }
        }
        let creator = Some(Actor::Creator(Id::new(Scope([9; 16]), 2).unwrap()));
        let full = sync_as(&tree, &kept, &mut w, creator);
        for k in &kids {
            assert!(
                full.record(k).is_some(),
                "the creator's copy holds the building's children"
            );
        }
    }

    /// #10015: one field's record that does not read is left out of every Soul's copy, and named once; all the rest of
    /// the world is in it, the thing it belongs to and its other fields with it.
    #[test]
    fn a_fields_record_that_does_not_read_is_left_out_and_the_rest_comes() {
        use replica::effects::{Body, Cause, Change, ChangeRec, Effect, Envelope, Part, Rest};
        use replica::world_model::Audience;
        let generated = testworld::generate(1, 8).expect("the synthetic world");
        let mut im = import_eden::load(&generated.text).expect("the imported world");
        let building = im.nodes["building"];
        let node = |h| im.tree.node(h).unwrap();
        let (root, b) = (node(im.tree.root()).id(), im.tree.handle(building).unwrap());
        let kind = plain(node(b).kind().as_str()).to_owned();
        let floor = node(im.tree.children(b).unwrap()[0]).id();
        let ground = im.tree.handle(node(b).parent().unwrap()).unwrap();
        let other = (im.tree.children(ground).unwrap().iter())
            .map(|h| node(*h).id())
            .find(|id| *id != building)
            .expect("a thing in the open");
        // Two fields, each enough for a record of its own (`tree::FIELD_APART`), one naming the floor, which is inside.
        let header = import_eden::header(root, &im.rules).unwrap();
        let rows = |last: Id| {
            let row = |id: Id| Value::Array(vec![Value::Uint(7), id.to_value(), root.to_value()]);
            Value::Array(
                [[root; 40].as_slice(), &[last]]
                    .concat()
                    .into_iter()
                    .map(row)
                    .collect(),
            )
        };
        let set = |(field, to)| ChangeRec {
            change: Change::Set {
                node: other,
                field,
                to,
                by: None,
            },
            rest: Rest::new(),
        };
        let effect = Effect {
            envelope: Envelope {
                sequence: im.tree.next(),
                at: 0,
                cause: Cause::World,
                actor: Actor::World,
                audience: Audience::Everyone,
                node: other,
            },
            body: Body::Changes([(201, rows(floor)), (207, rows(root))].map(set).to_vec()),
            events: None,
            rest: Rest::new(),
        };
        let part = Value::Map(BTreeMap::from([
            (1, Value::Bytes(header.hash().to_bytes())),
            (2, Value::Array(vec![effect.to_value()])),
        ]));
        let part = Part::read(&encode(&part).unwrap()).unwrap();
        let before = im.tree.seal().unwrap();
        im.tree.apply(&header, &part).expect("applied");
        let after = im.tree.seal().unwrap();
        let lost = (after.nodes.iter().zip(&after.ids))
            .find(|(_, id)| **id == (other, 201))
            .map(|((h, _), _)| h.to_bytes())
            .expect("the field's own record");
        let all: Vec<(Vec<u8>, &[u8])> = (before.nodes.iter().chain(&after.nodes))
            .map(|(h, r)| (h.to_bytes(), r.as_slice()))
            .collect();
        let holding = |but: Option<&Vec<u8>>| {
            let mut kept = Records::default();
            let held = all.iter().filter(|(h, _)| Some(h) != but);
            kept.extend(held.map(|(h, r)| (h.as_slice(), *r)));
            kept
        };
        let rule = parse(r#"{"closed": {"audience": {"rule": "creator"}, "fields": []}}"#).unwrap();
        let closed = Closed::of(&[(kind, rule)]);
        // The things a copy has a record of, and which of the two fields.
        let read = |copy: &sync::Copy| {
            let (mut things, mut fields) = (BTreeSet::new(), BTreeSet::new());
            for h in copy.reach().unwrap() {
                let Ok(Value::Map(m)) = decode(copy.record(&h).unwrap()).map(|d| d.value) else {
                    continue;
                };
                things.extend(m.get(&1).and_then(|v| replica::effects::read_id(v).ok()));
                if let Some(Value::Map(f)) = m.get(&6) {
                    fields.extend(f.keys().copied().filter(|n| [201, 207].contains(n)));
                }
            }
            (things, fields)
        };
        let [one, two] = [1, 2].map(|n| Some(Actor::Soul(Id::new(Scope([9; 16]), n).unwrap())));
        let mut w = Withhold::new(closed.clone());
        let (things, fields) = read(&sync_as(&im.tree, &holding(None), &mut w, one));
        assert_eq!(fields, BTreeSet::from([201, 207]));
        assert!(things.contains(&other) && w.left_out().is_empty());

        let (short, mut w) = (holding(Some(&lost)), Withhold::new(closed));
        for asker in [one, two, one] {
            let copy = sync_as(&im.tree, &short, &mut w, asker);
            assert_eq!(read(&copy), (things.clone(), BTreeSet::from([207])));
            assert_eq!(*w.left_out(), BTreeSet::from([lost.clone()]), "named once");
        }
        let asked = withheld(&im.tree, &short, &mut w, 1, one, false).records(&[lost]);
        assert_eq!(asked.unwrap(), [Vec::<u8>::new()], "nor by its hash");
    }

    /// #9213: a thing in the open lists a link to a token beside it, one to a floor of a closed building and one to
    /// another thing in the open. A Soul's copy never names the floor, and names the token until it is put in the
    /// building and again once it is taken out; the link to the thing in the open stays throughout, and the creator's
    /// copy holds all of it. A copy from before the token was hidden, two whose syncs the hiding came in the middle of
    /// (the open thing changed too, so the record each asks for is an older one) and one begun after end the same.
    #[test]
    fn a_link_to_a_thing_in_a_closed_container_is_left_out_of_a_souls_copy_while_it_is_inside() {
        use replica::effects::{
            Body, Cause, Change, ChangeRec, Effect, Envelope, Part, Rest, TransferRec,
        };
        use replica::encode::Name;
        use replica::pose::{Frame, Pose, Quat, Support, Vec3};
        use replica::world_model::{Audience, End};
        let generated = testworld::generate(1, 8).expect("the synthetic world");
        let mut im = import_eden::load(&generated.text).expect("the imported world");
        let building = im.nodes["building"];
        let root = im.tree.node(im.tree.root()).unwrap().id();
        let header = import_eden::header(root, &im.rules).unwrap();
        let b = im.tree.handle(building).unwrap();
        let ground = im.tree.node(b).unwrap().parent().unwrap();
        let kind = plain(im.tree.node(b).unwrap().kind().as_str()).to_owned();
        let named = |h| im.tree.node(h).unwrap().id();
        let floor = named(im.tree.children(b).unwrap()[0]);
        let mut beside = im
            .tree
            .children(im.tree.handle(ground).unwrap())
            .unwrap()
            .iter()
            .map(|h| named(*h))
            .filter(|id| *id != building);
        let [open, other, token] =
            [(); 3].map(|()| beside.next().expect("three things in the open"));
        let id = |n: u64| Id::new(root.scope(), 9_213_000 + n).unwrap();
        let link = |n, a, b, owner| Change::Link {
            link: id(n),
            ty: Name::new("eden:tag").unwrap(),
            ends: [a, b],
            owner,
            audience: Audience::Everyone,
        };
        let entry = |node, body| Effect {
            envelope: Envelope {
                sequence: 0,
                at: 0,
                cause: Cause::World,
                actor: Actor::World,
                audience: Audience::Everyone,
                node,
            },
            body,
            events: None,
            rest: Rest::new(),
        };
        let changes = |node, cs: Vec<Change>| {
            let rec = |change| ChangeRec {
                change,
                rest: Rest::new(),
            };
            entry(node, Body::Changes(cs.into_iter().map(rec).collect()))
        };
        // The token carried from where it is into `to`: a leave and an arrive.
        let carried = |n, to| {
            let pose = Pose {
                frame: Frame {
                    node: to,
                    slot: None,
                },
                position: Vec3::ZERO,
                orientation: Quat::IDENTITY,
                support: Support::Surface {
                    surface: to,
                    height: 0,
                },
            };
            let leave = TransferRec::Leave {
                transfer: id(n),
                node: token,
                lineage: header.lineage,
                zone: header.zone,
                pose,
            };
            let arrive = TransferRec::Arrive {
                transfer: id(n),
                carried: Vec::new(),
            };
            [
                entry(token, Body::Transfer(leave)),
                entry(to, Body::Transfer(arrive)),
            ]
        };
        let apply = |tree: &mut Tree, kept: &mut Records, mut effects: Vec<Effect>| {
            for (n, e) in (tree.next()..).zip(&mut effects) {
                e.envelope.sequence = n;
            }
            let effects = effects.iter().map(Effect::to_value).collect();
            let part = Value::Map(BTreeMap::from([
                (1, Value::Bytes(header.hash().to_bytes())),
                (2, Value::Array(effects)),
            ]));
            let part = Part::read(&encode(&part).unwrap()).unwrap();
            tree.apply(&header, &part).expect("applied");
            kept.keep(&tree.seal().expect("sealed"));
            part
        };
        let has = |bytes: &[u8], id: Id| {
            let id = encode(&id.to_value()).unwrap();
            bytes.windows(id.len()).any(|w| w == id)
        };
        // How many records of a copy name `id`.
        let naming = |copy: &sync::Copy, id: Id| {
            let held = copy.reach().unwrap();
            let named = |h: &&Vec<u8>| copy.record(h).is_some_and(|r| has(r, id));
            held.iter().filter(named).count()
        };
        // One sync of `copy` for `asker` at `version`, from the top.
        let sync = |tree: &Tree,
                    kept: &Records,
                    w: &mut Withhold,
                    version,
                    asker,
                    copy: &mut sync::Copy| {
            let mut src = withheld(tree, kept, w, version, asker, true);
            copy.sync(&[root], &mut src).expect("the sync finishes");
        };

        let mut kept = Records::default();
        kept.keep(&im.tree.seal().unwrap());
        let ties = vec![
            link(1, open, floor, End::First),
            link(2, floor, open, End::Second),
            link(4, open, other, End::First),
            link(5, open, token, End::First),
        ];
        let its_own = changes(floor, vec![link(3, floor, open, End::First)]);
        // #9226: fields that name the floor, which is inside, and the token: rows as an activity's members are, enough
        // of them for a record of their own (`tree::FIELD_APART`), pairs, one thing alone and a thing with a number.
        let rows = |named: &[Id]| {
            let row = |id: &Id| Value::Array(vec![Value::Uint(7), id.to_value(), root.to_value()]);
            Value::Array(named.iter().map(row).collect())
        };
        let many: Vec<Id> = (0..40).map(|n| [root, open][n % 2]).collect();
        let with = |more: &[Id]| [many.as_slice(), more].concat();
        let pairs = |a: Value| Value::Array(vec![Value::Array(vec![a, root.to_value()])]);
        let set = |field, to| Change::Set {
            node: other,
            field,
            to,
            by: None,
        };
        let fields = [
            set(201, rows(&with(&[floor, token]))),
            set(202, pairs(token.to_value())),
            set(203, Value::Array(vec![token.to_value()])),
            set(204, Value::Array(vec![token.to_value(), Value::Uint(3)])),
            set(205, rows(&[floor])),
            set(206, floor.to_value()),
        ];
        let first = vec![
            changes(open, ties),
            its_own,
            changes(other, fields.to_vec()),
        ];
        apply(&mut im.tree, &mut kept, first);
        // What `copy` has of the field `n` that names them.
        let field = |copy: &sync::Copy, n: u64| {
            let held = copy.reach().unwrap();
            let of = |h: &Vec<u8>| match decode(copy.record(h)?).ok()?.value {
                Value::Map(m) if m.get(&1) == Some(&other.to_value()) => match m.get(&6)? {
                    Value::Map(f) => f.get(&n).cloned(),
                    _ => None,
                },
                _ => None,
            };
            held.iter().find_map(of)
        };
        let rule = parse(r#"{"closed": {"audience": {"rule": "creator"}, "fields": []}}"#).unwrap();
        let mut w = Withhold::new(Closed::of(&[(kind, rule)]));
        let soul = Some(Actor::Soul(Id::new(Scope([9; 16]), 1).unwrap()));
        let creator = Some(Actor::Creator(Id::new(Scope([9; 16]), 2).unwrap()));
        // What a Soul's copy and the creator's say of each link, with the token in the open or inside.
        let look = |tree: &Tree, copy: &sync::Copy, full: &sync::Copy, token_seen: bool| {
            for (n, seen) in [
                (1, false),
                (2, false),
                (3, false),
                (4, true),
                (5, token_seen),
            ] {
                assert_eq!(naming(copy, id(n)), usize::from(seen), "link {n}");
                assert_eq!(naming(full, id(n)), 1, "the creator's link {n}");
            }
            assert_eq!(naming(copy, floor), 0, "the floor is named nowhere");
            assert_eq!(naming(copy, token) > 0, token_seen, "the token");
            let seen = |v: Value| token_seen.then_some(v);
            let named = token.to_value();
            let of = |n| field(copy, n);
            let ids = if token_seen {
                rows(&with(&[token]))
            } else {
                rows(&many)
            };
            assert_eq!(
                of(201),
                Some(ids),
                "the rows but those that name one inside"
            );
            let first = seen(named.clone()).unwrap_or(Value::Uint(0));
            assert_eq!(of(202), Some(pairs(first)), "a free place in the pair");
            let alone = seen(named.clone()).into_iter().collect();
            assert_eq!(of(203), Some(Value::Array(alone)), "none, as a list");
            let with_number = seen(Value::Array(vec![named, Value::Uint(3)]));
            assert_eq!(of(204), with_number, "all of it or nothing");
            assert_eq!(of(205), Some(rows(&[])));
            assert_eq!(of(206), None);
            assert_eq!(field(full, 206), Some(floor.to_value()), "the creator's");
            assert!(tree.handle(token).is_some());
        };
        let (mut before, mut cut, mut late, mut full) = Default::default();
        sync(&im.tree, &kept, &mut w, 1, soul, &mut before);
        sync(&im.tree, &kept, &mut w, 1, creator, &mut full);
        look(&im.tree, &before, &full, true);
        // Two other syncs begin: each is told the top's hash, and asks for the rest after the token is put away.
        let begin = |tree: &Tree, kept: &Records, w: &mut Withhold, copy: &mut sync::Copy| {
            let mut src = withheld(tree, kept, w, 1, soul, false);
            let top = src.hashes(&[root]).unwrap();
            let top = top.into_iter().map(|h| h.map(Hash::to_bytes)).collect();
            sync::Copy::compare(copy, &[root], top)
        };
        let finish =
            |tree: &Tree, kept: &Records, w: &mut Withhold, copy: &mut sync::Copy, mut half| {
                let mut src = withheld(tree, kept, w, 1, soul, false);
                loop {
                    let asked = copy.ask(&mut half, usize::MAX);
                    if asked.is_empty() {
                        break;
                    }
                    let got = src.records(&asked).unwrap();
                    assert!(
                        !got.iter().any(|r| has(r, token)),
                        "a record from before the token was hidden is not given after"
                    );
                    copy.take(&mut half, &asked, got).unwrap();
                }
                copy.finish(half).unwrap();
            };
        let half = begin(&im.tree, &kept, &mut w, &mut cut);
        let last = begin(&im.tree, &kept, &mut w, &mut late);

        let mut hide = carried(6, building).to_vec();
        hide.push(changes(open, vec![link(7, open, other, End::First)]));
        // A field written in the same part, naming both again: the index of what fields name follows it.
        hide.push(changes(
            other,
            vec![set(203, Value::Array(vec![token.to_value()]))],
        ));
        let part = apply(&mut im.tree, &mut kept, hide);
        w.applied(&im.tree, &part);
        // The first goes on before the Soul's redaction is made again: the record it asks for is one of its current
        // redaction, older than the tree. The second goes on after, and asks for a past one.
        finish(&im.tree, &kept, &mut w, &mut cut, half);
        sync(&im.tree, &kept, &mut w, 2, soul, &mut before);
        sync(&im.tree, &kept, &mut w, 2, creator, &mut full);
        look(&im.tree, &before, &full, false);
        finish(&im.tree, &kept, &mut w, &mut late, last);
        let mut after = sync::Copy::default();
        sync(&im.tree, &kept, &mut w, 2, soul, &mut cut);
        sync(&im.tree, &kept, &mut w, 2, soul, &mut late);
        sync(&im.tree, &kept, &mut w, 2, soul, &mut after);
        for copy in [&before, &cut, &late] {
            assert_eq!(copy.roots(), after.roots());
            assert_eq!(copy.reach().unwrap(), after.reach().unwrap());
        }

        let part = apply(&mut im.tree, &mut kept, carried(8, ground).to_vec());
        w.applied(&im.tree, &part);
        for (asker, copy) in [
            (soul, &mut before),
            (soul, &mut cut),
            (soul, &mut late),
            (soul, &mut after),
            (creator, &mut full),
        ] {
            sync(&im.tree, &kept, &mut w, 3, asker, copy);
        }
        look(&im.tree, &before, &full, true);
        for copy in [&cut, &late, &after] {
            assert_eq!(copy.roots(), before.roots());
            assert_eq!(copy.reach().unwrap(), before.reach().unwrap());
        }
    }

    /// #3915: a thing in a closed container that is itself in a closed container is given, by its id or by the hash of
    /// any record of it there ever was, to those each of the two shows it to: by the container's own rule, or because
    /// that Soul put the thing into it, itself or in what held it then. A body in the inner one stays its own Soul's to
    /// ask for, and the world's creator is given all. The inner containers stand in the open first, where only their
    /// own rule counts. Then with things that are no containers: what a Soul puts on one that stands inside is its to
    /// ask for, and neither that one nor what somebody else put on it; one a Soul brings in is its with what stood on
    /// it then, not with what somebody else or the world puts on it later, also when that Soul moves it about inside.
    #[test]
    fn a_thing_in_a_closed_container_in_another_is_given_to_those_both_show_it_to() {
        use replica::effects::{
            Body, Cause, Change, ChangeRec, Effect, Envelope, FIXTURE_HEADER, FIXTURES, Header,
            Rest, TransferRec, fixture_bytes,
        };
        use replica::pose::{Frame, Pose, Quat, Support, Vec3};
        use replica::world_model::{Audience, End};
        /// Who is given each thing: these Souls and the creator, or everyone.
        type Given = Vec<(Id, Option<Vec<Id>>)>;
        let h = Header::read(&fixture_bytes(FIXTURE_HEADER).unwrap()).unwrap();
        let kind = |name: &str| {
            let mut of = h.kinds.iter().filter(|k| plain(k.as_str()) == name);
            of.next().expect("a kind of the fixture").clone()
        };
        let mut tree = Tree::start(h.zone, kind("souls:place"));
        let base = FIXTURES.iter().find(|(n, _)| *n == "0-base").unwrap().1;
        let base = Part::read(&fixture_bytes(base).unwrap()).unwrap();
        tree.apply(&h, &base).unwrap();
        let zone = h.zone;
        let id = |n: u64| Id::new(zone.scope(), 3_915_000 + n).unwrap();
        let soul = |n: u64| Id::new(Scope([9; 16]), n).unwrap();
        let (outer, body) = (id(1), id(2));
        // Four containers and the thing in each.
        let inner = [11, 12, 13, 14].map(id);
        let key = [21, 22, 23, 24].map(id);
        // Two things that hold others in the open, and what comes to stand on them or in the second container.
        let [stands, brought] = [41, 42].map(id);
        let on = [51, 52, 53, 54, 55, 56].map(id);
        // One who may open the first two; one who puts the first's thing in; one who puts in the second's and then the
        // second itself; one who may open the third and puts in the third and the fourth; one whose body is in the
        // first; and one who does nothing.
        let [opens, puts, both, carries, hides, passes] = [1, 2, 3, 4, 5, 6].map(soul);
        let creator = Actor::Creator(soul(7));
        let pose = |to| Pose {
            frame: Frame {
                node: to,
                slot: None,
            },
            position: Vec3::ZERO,
            orientation: Quat::IDENTITY,
            support: Support::Surface {
                surface: to,
                height: 0,
            },
        };
        let entry = |node, actor, body| Effect {
            envelope: Envelope {
                sequence: 0,
                at: 0,
                cause: Cause::World,
                actor,
                audience: Audience::Everyone,
                node,
            },
            body,
            events: None,
            rest: Rest::new(),
        };
        let transfers = std::cell::Cell::new(100);
        // `thing` put into `to` by `actor`: a leave and an arrive.
        let put = |actor, thing, to| {
            transfers.set(transfers.get() + 1);
            let transfer = id(transfers.get());
            let leave = TransferRec::Leave {
                transfer,
                node: thing,
                lineage: h.lineage,
                zone,
                pose: pose(to),
            };
            let arrive = TransferRec::Arrive {
                transfer,
                carried: Vec::new(),
            };
            [
                entry(thing, actor, Body::Transfer(leave)),
                entry(to, Actor::World, Body::Transfer(arrive)),
            ]
        };
        let rule = |r: &str| {
            let entry = format!(r#"{{"closed": {{"audience": {{"rule": "{r}"}}, "fields": []}}}}"#);
            parse(&entry).unwrap()
        };
        let mut w = Withhold::new(Closed::of(&[
            ("souls:room".to_owned(), rule("creator")),
            ("souls:crate".to_owned(), rule("owner")),
        ]));
        let mut kept = Records::default();
        let apply = |tree: &mut Tree, kept: &mut Records, w: &mut Withhold, mut es: Vec<Effect>| {
            for (n, e) in (tree.next()..).zip(&mut es) {
                e.envelope.sequence = n;
            }
            let part = Part::of_effects(h.hash().to_bytes(), es).unwrap();
            tree.apply(&h, &part).expect("applied");
            kept.keep(&tree.seal().expect("sealed"));
            w.applied(tree, &part);
        };

        // Every hash a copy was ever given a record by, and every one a thing's own record ever had.
        let mut hashes: BTreeSet<Vec<u8>> = BTreeSet::new();
        let mut look = |tree: &Tree, kept: &Records, w: &mut Withhold, version, given: &Given| {
            let has = |bytes: &[u8], id: Id| {
                let id = encode(&id.to_value()).unwrap();
                bytes.windows(id.len()).any(|w| w == id)
            };
            let souls = [opens, puts, both, carries, hides, passes];
            let souls = souls.map(|s| Some(Actor::Soul(s)));
            let askers: Vec<_> = souls.into_iter().chain([Some(creator), None]).collect();
            let mut copies = Vec::new();
            for &asker in &askers {
                let mut src = withheld(tree, kept, w, version, asker, true);
                let mut copy = sync::Copy::default();
                copy.sync(&[zone], &mut src).expect("the sync finishes");
                hashes.extend(copy.reach().unwrap());
                copies.push(copy);
            }
            for (thing, _) in given {
                let n = tree.node(tree.handle(*thing).unwrap()).unwrap();
                hashes.insert(n.sealed().unwrap().to_bytes());
            }
            for (&asker, copy) in askers.iter().zip(&copies) {
                let mut src = withheld(tree, kept, w, version, asker, false);
                // The record of a hash: none for one refused as unknown, as one made for another asker is.
                let record = |src: &mut Withheld<'_>, h: &Vec<u8>| {
                    let r = src.records(std::slice::from_ref(h));
                    r.map_or_else(|_| Vec::new(), |mut r| r.pop().unwrap_or_default())
                };
                let (mut unseen, mut away, mut told) = (Vec::new(), Vec::new(), Vec::new());
                for (thing, to) in given {
                    let says = format!("{version}: {thing:?} to {asker:?}");
                    let seen = match (asker, to) {
                        (Some(Actor::Creator(_) | Actor::World), _) | (_, None) => true,
                        (Some(Actor::Soul(s)), Some(to)) => to.contains(&s),
                        (None, Some(_)) => false,
                    };
                    let hash = src.hashes(&[*thing]).unwrap().remove(0);
                    assert_eq!(hash.is_some(), seen, "{says}, by its id");
                    if let Some(hash) = hash {
                        let r = record(&mut src, &hash.to_bytes());
                        assert!(has(&r, *thing), "{says}, by the hash it was told");
                        told.push(r);
                    } else {
                        unseen.push(*thing);
                    }
                    // A whole copy goes down from the top, so it does not come to a body in what is withheld.
                    let node = tree.node(tree.handle(*thing).unwrap()).unwrap();
                    let reached = seen && !node.parent().is_some_and(|up| away.contains(&up));
                    if !reached {
                        away.push(*thing);
                    }
                    let held = copy.reach().unwrap();
                    let names = |h: &Vec<u8>| copy.record(h).is_some_and(|r| has(r, *thing));
                    assert_eq!(held.iter().any(names), reached, "{says}, in its copy");
                }
                // Nor does a record a Soul is given count one of them: what holds it lists no hash of it.
                let copied = copy.reach().unwrap().into_iter();
                told.extend(copied.filter_map(|h| copy.record(&h).map(|r| r.to_vec())));
                for thing in unseen.iter().filter(|_| asker.is_some()) {
                    let node = tree.node(tree.handle(*thing).unwrap()).unwrap();
                    let real = node.sealed().unwrap().to_bytes();
                    let lists = |r: &Vec<u8>| r.windows(real.len()).any(|w| w == real);
                    assert!(
                        !told.iter().any(lists),
                        "{version}: {thing:?} counted for {asker:?}"
                    );
                }
                for h in &hashes {
                    let r = record(&mut src, h);
                    // The record of a thing the asker is told of says where that is: its parent and its poses.
                    let r = match decode(&r).map(|d| d.value) {
                        Ok(Value::Map(mut m)) => {
                            m.retain(|field, _| ![3, 7, 8].contains(field));
                            encode(&Value::Map(m)).unwrap()
                        }
                        _ => r,
                    };
                    for thing in &unseen {
                        assert!(
                            !has(&r, *thing),
                            "{version}: {thing:?} to {asker:?}, by {h:?}"
                        );
                    }
                }
                let got = bodies(&mut src, Value::Uint(version));
                let Some(Value::Array(got)) = got.get(&wire::BODIES) else {
                    panic!("the bodies: {got:?}")
                };
                let own = usize::from(asker == Some(Actor::Soul(hides)));
                assert_eq!(got.len(), own, "{version}: the bodies of {asker:?}");
            }
        };

        let create = |node, name| Change::Create {
            node,
            kind: kind(name),
            pose: pose(zone),
            audience: Audience::Everyone,
            fields: BTreeMap::new(),
        };
        let link = |n, ty: &str, ends| Change::Link {
            link: id(n),
            ty: Name::new(ty).unwrap(),
            ends,
            owner: End::First,
            audience: Audience::Everyone,
        };
        let mut made = vec![create(outer, "souls:room"), create(body, "souls:body")];
        made.extend(inner.map(|n| create(n, "souls:crate")));
        made.extend(key.map(|n| create(n, "souls:key")));
        made.extend([stands, brought].map(|n| create(n, "souls:sofa")));
        made.extend(on.map(|n| create(n, "souls:key")));
        made.extend([
            link(31, "souls:owns", [inner[0], opens]),
            link(32, "souls:owns", [inner[1], opens]),
            link(33, "souls:owns", [inner[2], carries]),
            link(34, "souls:body-of", [body, hides]),
        ]);
        let made = made.into_iter().map(|change| ChangeRec {
            change,
            rest: Rest::new(),
        });
        let made = entry(zone, Actor::World, Body::Changes(made.collect()));
        apply(&mut tree, &mut kept, &mut w, vec![made]);
        let everyone = |ids: &[Id]| -> Given { ids.iter().map(|id| (*id, None)).collect() };
        look(
            &tree,
            &kept,
            &mut w,
            1,
            &[everyone(&inner), everyone(&key), everyone(&[body])].concat(),
        );

        // A thing into each of the four, which stand in the open, and the body into the first.
        let into = [
            put(Actor::Soul(puts), key[0], inner[0]),
            put(Actor::Soul(both), key[1], inner[1]),
            put(Actor::World, key[2], inner[2]),
            put(Actor::World, key[3], inner[3]),
            put(Actor::World, body, inner[0]),
        ];
        apply(&mut tree, &mut kept, &mut w, into.concat());
        let mut open = everyone(&inner);
        open.extend([
            (key[0], Some(vec![opens, puts])),
            (key[1], Some(vec![opens, both])),
            (key[2], Some(vec![carries])),
            (key[3], Some(vec![])),
            (body, Some(vec![opens, hides])),
        ]);
        look(&tree, &kept, &mut w, 2, &open);

        // And the four into the other, which only the creator sees into.
        let into = [
            put(Actor::World, inner[0], outer),
            put(Actor::Soul(both), inner[1], outer),
            put(Actor::Soul(carries), inner[2], outer),
            put(Actor::Soul(carries), inner[3], outer),
        ];
        apply(&mut tree, &mut kept, &mut w, into.concat());
        let inside = vec![
            (inner[0], Some(vec![])),
            (inner[1], Some(vec![both])),
            (inner[2], Some(vec![carries])),
            (inner[3], Some(vec![carries])),
            (key[0], Some(vec![])),
            (key[1], Some(vec![both])),
            (key[2], Some(vec![carries])),
            (key[3], Some(vec![])),
            (body, Some(vec![hides])),
        ];
        look(&tree, &kept, &mut w, 3, &inside);

        // Out again: their own rule alone.
        let out = inner.map(|n| put(Actor::World, n, zone));
        apply(&mut tree, &mut kept, &mut w, out.concat());
        look(&tree, &kept, &mut w, 4, &open);

        // One thing on each of the two in the open; then the world stands the first in the room, and a Soul brings in
        // the second. The second container is in there again too.
        let into = [
            put(Actor::World, on[0], stands),
            put(Actor::World, on[1], brought),
        ];
        apply(&mut tree, &mut kept, &mut w, into.concat());
        let into = [
            put(Actor::World, stands, outer),
            put(Actor::Soul(carries), brought, outer),
            put(Actor::Soul(both), inner[1], outer),
        ];
        apply(&mut tree, &mut kept, &mut w, into.concat());
        let mut inside = vec![
            (stands, Some(vec![])),
            (brought, Some(vec![carries])),
            (inner[1], Some(vec![both])),
            (on[0], Some(vec![])),
            (on[1], Some(vec![carries])),
            (key[1], Some(vec![both])),
        ];
        look(&tree, &kept, &mut w, 5, &inside);

        // More put on the two and in the container while they are inside: each to the Soul that put it there alone, the
        // world's to nobody. The last by one whom neither container's rule shows what is in it.
        let into = [
            put(Actor::Soul(puts), on[2], stands),
            put(Actor::Soul(both), on[3], brought),
            put(Actor::World, on[4], brought),
            put(Actor::Soul(puts), on[5], inner[1]),
        ];
        apply(&mut tree, &mut kept, &mut w, into.concat());
        inside.extend([
            (on[2], Some(vec![puts])),
            (on[3], Some(vec![both])),
            (on[4], Some(vec![])),
            (on[5], Some(vec![puts])),
        ]);
        look(&tree, &kept, &mut w, 6, &inside);

        // Moved about inside, on to the first, by the Soul that brought it in: that Soul is told of no more.
        let about = put(Actor::Soul(carries), brought, stands);
        apply(&mut tree, &mut kept, &mut w, about.to_vec());
        look(&tree, &kept, &mut w, 7, &inside);

        // And by the creator, back beside it: that Soul is given it no more, but still what came in with it, on it.
        let about = put(creator, brought, outer);
        apply(&mut tree, &mut kept, &mut w, about.to_vec());
        let now = |inside: &mut Given, changed: &[(Id, Vec<Id>)]| {
            for (id, to) in changed {
                let was = inside.iter_mut().find(|(thing, _)| thing == id).unwrap();
                was.1 = Some(to.clone());
            }
        };
        now(&mut inside, &[(brought, vec![])]);
        look(&tree, &kept, &mut w, 8, &inside);

        // The second container taken out by the creator and put in again, in two parts: whoever put it and what it
        // holds in there before is no longer given either.
        for to in [zone, outer] {
            let by_creator = put(creator, inner[1], to);
            apply(&mut tree, &mut kept, &mut w, by_creator.to_vec());
        }
        now(
            &mut inside,
            &[(inner[1], vec![]), (key[1], vec![]), (on[5], vec![])],
        );
        look(&tree, &kept, &mut w, 9, &inside);

        // Out again, and what the container holds goes by that one's rule and who put it there.
        let out = [brought, stands, inner[1]].map(|n| put(Actor::World, n, zone));
        apply(&mut tree, &mut kept, &mut w, out.concat());
        let mut open = everyone(&[stands, brought, inner[1]]);
        open.extend(everyone(&on[..5]));
        open.extend([
            (key[1], Some(vec![opens, both])),
            (on[5], Some(vec![opens, puts])),
        ]);
        look(&tree, &kept, &mut w, 10, &open);
    }

    /// #9509: a Soul's bodies, asked for by its links, are the records a whole copy of the world has that tie a body to
    /// it, which is how they were found before: one body, two, one given to another Soul, one inside a closed building,
    /// one gone, and none. Nobody else is answered with them, and no more is read of a world of 17,000 things, which was
    /// past the 16,384 records a gateway read before it gave up.
    #[test]
    fn i9509_a_souls_bodies_are_those_a_whole_copy_of_the_world_names() {
        use replica::effects::{Body, Cause, Change, ChangeRec, Effect, Envelope, Part, Rest};
        use replica::world_model::{Audience, End};
        let soul = |n| Id::new(Scope([9; 16]), n).unwrap();
        // The things the world is made with, and copies of one of them added to it.
        let read = |things: usize, copies: u64| {
            let generated = testworld::generate(1, things).expect("the synthetic world");
            let mut im = import_eden::load(&generated.text).expect("the imported world");
            let root = im.tree.node(im.tree.root()).unwrap().id();
            let header = import_eden::header(root, &im.rules).unwrap();
            let building = im.nodes["building"];
            let b = im.tree.handle(building).unwrap();
            let ground = im.tree.node(b).unwrap().parent().unwrap();
            let kind = plain(im.tree.node(b).unwrap().kind().as_str()).to_owned();
            let named = |h| im.tree.node(h).unwrap().id();
            let floor = named(im.tree.children(b).unwrap()[0]);
            let ground = im.tree.handle(ground).unwrap();
            let mut beside = (im.tree.children(ground).unwrap().iter())
                .filter(|h| im.tree.children(**h).is_none_or(<[_]>::is_empty))
                .map(|h| named(*h))
                .filter(|id| *id != building);
            let [one, two] = [(); 2].map(|()| beside.next().expect("a thing in the open"));
            let mut kept = Records::default();
            kept.keep(&im.tree.seal().unwrap());
            let rule =
                parse(r#"{"closed": {"audience": {"rule": "creator"}, "fields": []}}"#).unwrap();
            let mut w = Withhold::new(Closed::of(&[(kind, rule)]));
            let id = |n: u64| Id::new(root.scope(), 9_509_000 + n).unwrap();
            let tie = |n, body, to| Change::Link {
                link: id(n),
                ty: Name::new("souls:body-of").unwrap(),
                ends: [body, to],
                owner: End::First,
                audience: Audience::Everyone,
            };
            let untie = |n| Change::Unlink { link: id(n) };
            let like = im.tree.node(im.tree.handle(one).unwrap()).unwrap();
            let at = like.place().unwrap();
            let pose = replica::pose::Pose {
                frame: replica::pose::Frame {
                    node: like.parent().unwrap(),
                    slot: like.slot(),
                },
                position: at.position,
                orientation: at.orientation,
                support: at.support,
            };
            let more = (0..copies).map(|n| Change::Create {
                node: Id::new(root.scope(), 9_500_000 + n).unwrap(),
                kind: like.kind().clone(),
                pose,
                audience: like.audience(),
                fields: like.fields().clone(),
            });
            let more = more.collect();
            // Each step's changes at a node, and the bodies the first Soul and the second then have.
            let steps = [
                (pose.frame.node, more, vec![], vec![]),
                (one, vec![tie(1, one, soul(1))], vec![one], vec![]),
                (two, vec![tie(2, two, soul(1))], vec![one, two], vec![]),
                (
                    one,
                    vec![untie(1), tie(3, one, soul(2))],
                    vec![two],
                    vec![one],
                ),
                // Inside a closed building a body is still its own Soul's to read (#7375); that of two is its first's.
                (
                    floor,
                    vec![tie(4, floor, soul(2))],
                    vec![two],
                    vec![one, floor],
                ),
                (
                    floor,
                    vec![untie(4), tie(5, floor, soul(1)), tie(6, floor, soul(2))],
                    vec![two, floor],
                    vec![one],
                ),
                (
                    two,
                    vec![Change::Remove { node: two }],
                    vec![floor],
                    vec![one],
                ),
                (one, vec![untie(3)], vec![floor], vec![]),
            ];
            let mut cost = Vec::new();
            for (version, (node, changes, first, second)) in (1..).zip(steps) {
                let mut changes = changes.into_iter().peekable();
                while changes.peek().is_some() {
                    let changes = (changes.by_ref().take(200))
                        .map(|change| ChangeRec {
                            change,
                            rest: Rest::new(),
                        })
                        .collect();
                    let effect = Effect {
                        envelope: Envelope {
                            sequence: im.tree.next(),
                            at: 0,
                            cause: Cause::World,
                            actor: Actor::World,
                            audience: Audience::Everyone,
                            node,
                        },
                        body: Body::Changes(changes),
                        events: None,
                        rest: Rest::new(),
                    };
                    let part = Part::of_effects(header.hash().to_bytes(), vec![effect]).unwrap();
                    im.tree.apply(&header, &part).expect("applied");
                    kept.keep(&im.tree.seal().expect("sealed"));
                }
                let mut ask = |asker| {
                    let mut src = withheld(&im.tree, &kept, &mut w, version, asker, true);
                    let was = im.tree.reads();
                    let mut got = bodies(&mut src, Value::Uint(version));
                    let now = im.tree.reads();
                    assert_eq!(got.remove(&1), Some(Value::Uint(version)));
                    let Some(Value::Array(records)) = got.remove(&wire::BODIES) else {
                        panic!("the bodies: {got:?}")
                    };
                    (records, (now.0 - was.0, now.1 - was.1))
                };
                let creator = Actor::Creator(soul(1));
                for nobody in [None, Some(creator), Some(Actor::Soul(soul(3)))] {
                    assert_eq!(ask(nobody).0, [], "none of theirs");
                }
                let (a, reads) = ask(Some(Actor::Soul(soul(1))));
                let (b, _) = ask(Some(Actor::Soul(soul(2))));
                cost.push(reads);
                for (n, got, has) in [(1, a, first), (2, b, second)] {
                    let body = |r: &[u8]| {
                        let Value::Map(m) = decode(r).unwrap().value else {
                            return None;
                        };
                        let links = match m.get(&9) {
                            Some(Value::Array(l)) => l.clone(),
                            _ => Vec::new(),
                        };
                        let to = soul(n).to_value();
                        let ties = |l: &Value| {
                            let Value::Array(pair) = l else { return false };
                            encode(&pair[1]).is_ok_and(|l| {
                                let to = encode(&to).unwrap();
                                l.windows(to.len()).any(|x| x == to)
                            })
                        };
                        links.iter().any(ties).then(|| m[&1].clone())
                    };
                    let mut got: Vec<(Value, Vec<u8>)> = (got.into_iter())
                        .map(|r| match r {
                            Value::Bytes(r) => (body(&r).expect("a body of its own"), r),
                            r => panic!("not a record: {r:?}"),
                        })
                        .collect();
                    got.sort_by_key(|(id, _)| encode(id).unwrap());
                    // A whole copy of the larger world is no part of the case: it is too much to take at each step.
                    if copies == 0 {
                        let whole = sync_as(&im.tree, &kept, &mut w, Some(Actor::Soul(soul(n))));
                        let mut named: Vec<(Value, Vec<u8>)> = (whole.reach().unwrap().iter())
                            .filter_map(|h| whole.record(h))
                            .filter_map(|r| Some((body(r)?, r.to_vec())))
                            .collect();
                        named.sort_by_key(|(id, _)| encode(id).unwrap());
                        assert_eq!(got, named, "step {version}, Soul {n}: as a whole copy says");
                    }
                    let mut has: Vec<Value> = has.iter().map(|b| b.to_value()).collect();
                    has.sort_by_key(|id| encode(id).unwrap());
                    let ids: Vec<Value> = got.into_iter().map(|(id, _)| id).collect();
                    assert_eq!(ids, has, "step {version}, Soul {n}");
                }
            }
            cost
        };
        assert_eq!(
            read(20, 0),
            read(10_000, 7000),
            "no more is read in a larger world"
        );
    }

    fn kept_record(kept: &Records, tree: &Tree, h: &[u8]) -> Vec<u8> {
        Served {
            tree,
            records: kept,
        }
        .records(&[h.to_vec()])
        .unwrap()
        .remove(0)
    }

    /// #4837: a records answer carries a library row's words beside the record that references them, and the text
    /// store's public words as before; a reference neither holds gets none.
    #[test]
    fn a_records_answer_carries_library_words_beside_their_record() {
        let text = crate::words::in_memory(Scope([3; 16])).unwrap();
        let said = text
            .write(
                b"a Soul's sign",
                replica::world_model::Audience::Everyone,
                Id::new(Scope([4; 16]), 1).unwrap(),
            )
            .unwrap();
        let title = crate::stock::reference("books", "title", 0).unwrap();
        let unknown = crate::stock::reference("books", "title", 1).unwrap();
        let library = BTreeMap::from([(title, b"How the Library Began".to_vec())]);
        let at = |r: Id| {
            Value::Map(BTreeMap::from([(
                replica::audience::REFERENCE,
                r.to_value(),
            )]))
        };
        let record = encode(&Value::Map(BTreeMap::from([
            (5, Value::Map(BTreeMap::from([(1, Value::Uint(1))]))),
            (
                6,
                Value::Map(BTreeMap::from([
                    (29, at(title)),
                    (30, at(said)),
                    (31, at(unknown)),
                ])),
            ),
        ])))
        .unwrap();
        let mut a = BTreeMap::from([(wire::RECORDS, Value::Array(vec![Value::Bytes(record)]))]);
        names::attach_words(&mut a, &|r| public_words(&library, &text, r));
        let Some(Value::Array(pairs)) = a.get(&names::PUBLIC_WORDS) else {
            panic!("public words beside the record: {a:?}")
        };
        let got: BTreeMap<Id, Vec<u8>> = pairs
            .iter()
            .filter_map(|p| match p {
                Value::Array(p) => match p.as_slice() {
                    [r, Value::Bytes(w)] => Some((replica::effects::read_id(r).ok()?, w.clone())),
                    _ => None,
                },
                _ => None,
            })
            .collect();
        assert_eq!(
            got,
            BTreeMap::from([
                (title, b"How the Library Began".to_vec()),
                (said, b"a Soul's sign".to_vec())
            ])
        );
    }
}
