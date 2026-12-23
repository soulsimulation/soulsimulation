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
//!
//! Requests reach it from the [`crate::answers::Door`] directly, so they never wait in the clock thread's queue.

use crate::answers::Reply;
#[cfg(test)]
use crate::closed::MADE_MOST;
use crate::closed::{Closed, Redaction, Withhold, actor_of_key};
use crate::measures;
use crate::record_read::{Reads, RecordRead};
use crate::views::names::{self, PublicNames};
use replica::apply::Replica;
use replica::effects::Part;
use replica::effects::{Actor, Refusal};
use replica::encode::{Name, Value, decode, encode};
use replica::ids::{Hash, Id, Scope, Version};
use replica::sync::{self, Records, Served, Source, wire};
use replica::tree::Tree;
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
/// How many seal times are kept: enough to age the small window ([`sync::SMALL_SEALS`]).
const SEAL_TIMES: usize = sync::SMALL_SEALS as usize + 1;

/// What the sync thread is handed.
pub(crate) enum ToSync {
    /// A durable tick's parts as stored, in order, read back on this thread, off the answers thread (#5707).
    Parts(Vec<Vec<u8>>),
    /// A sync request (its map, the request's number included) and where its answer goes.
    Ask(BTreeMap<u64, Value>, Reply),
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
        let mut reads = Reads::default();
        // Parts not yet applied (#1960), and when the copy was last sealed (none: not since start).
        let mut held: Vec<Arc<Part>> = Vec::new();
        let mut sealed_at: Option<Instant> = None;
        // When each recent seal was made: the age of the records' windows, for health.json.
        let mut seal_times: VecDeque<Instant> = VecDeque::new();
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
            match r {
                ToSync::Parts(_) => {}
                ToSync::Ask(mut ask, reply) => {
                    // Never the clock thread: a debug build panics there, a release build counts it.
                    sim::commit::off_clock();
                    let Some(n) = ask.remove(&wire::ASK) else {
                        continue;
                    };
                    let asker = ask.remove(&wire::ACTOR).and_then(|k| actor_of_key(&k));
                    // Parts are applied only SEAL_EVERY after the last seal, so this seals at most that often.
                    if unsealed && (ask.contains_key(&wire::IDS) || ask.contains_key(&wire::BODIES))
                    {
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
                    let now = Version {
                        lineage,
                        zone,
                        epoch,
                        sequence: copy.version(),
                    }
                    .to_value();
                    let place = copy.header().zone;
                    let version = copy.version();
                    let tree = copy.tree();
                    // Made when the copy was just sealed (a hashes request), and kept for the records asked after it.
                    if ask.contains_key(&wire::IDS) || ask.contains_key(&wire::BODIES) {
                        let served = Served {
                            tree,
                            records: &kept,
                        };
                        let mut read = |h: &[u8]| {
                            let mut s = Served {
                                tree: served.tree,
                                records: served.records,
                            };
                            s.records(&[h.to_vec()]).ok().and_then(|mut v| v.pop())
                        };
                        withhold.prepare(tree, version, asker, &mut read);
                    }
                    let mut src = Withheld {
                        served: Served {
                            tree,
                            records: &kept,
                        },
                        withhold: &withhold,
                        redaction: withhold.redaction(asker),
                        asker,
                        reads: &mut reads,
                        given: Vec::new(),
                    };
                    let mut a = if ask.contains_key(&wire::BODIES) {
                        bodies(&mut src, now)
                    } else {
                        sync::answer(&mut src, &[place], &ask, now)
                    };
                    if matches!(a.get(&wire::REFUSED), Some(Value::Text(t)) if t.as_str() == "sync-unknown-hash")
                    {
                        measures::SYNCS.unknown_hash();
                    }
                    a.insert(wire::ASK, n);
                    names::attach(&mut a, &src.given, &public_names);
                    // #3703: the public words of the text references these records hold.
                    names::attach_words(&mut a, &src.given, &|r| {
                        public_words(&library_words, &text, r)
                    });
                    measures::SYNCS.reads(reads.held());
                    if let Ok(frame) = encode(&Value::Map(a)) {
                        let _ = reply.send(frame);
                    }
                }
            }
        }
    })?;
    Ok(tx)
}

/// The world's records for one asker (#3915): a record under a closed container the asker may not see into is
/// answered with empty bytes, as a node not granted is in a hashes answer, so its copy never holds it.
struct Withheld<'a> {
    served: Served<'a>,
    withhold: &'a Withhold,
    redaction: Option<&'a Redaction>,
    asker: Option<Actor>,
    reads: &'a mut Reads,
    /// What was read of each record given with its bytes, for what goes beside it.
    given: Vec<Arc<RecordRead>>,
}

impl Withheld<'_> {
    /// The record `bytes`, of hash `h`, as the asker gets it now: empty where it is withheld.
    fn give(&mut self, h: &[u8], bytes: Vec<u8>) -> Vec<u8> {
        let read = self.reads.of(h, &bytes);
        if (self.withhold).withholds_record(self.served.tree, self.asker, &read) {
            return Vec::new();
        }
        self.given.push(read);
        bytes
    }
}

/// #9509: the answer to [`wire::BODIES`] at version `now`: the asking Soul's bodies, found by the tree's index of links,
/// each as the asker may read it. Which of them proves anything is the gateway's to judge. A creator, or a question
/// with no actor, has none.
fn bodies(src: &mut Withheld, now: Value) -> BTreeMap<u64, Value> {
    let tree = src.served.tree;
    let ids: BTreeSet<Id> = match src.asker {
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
        Err(e) => {
            let name = Name::new(e.name).unwrap_or_else(|| unreachable!("a refusal's name"));
            BTreeMap::from([(wire::REFUSED, Value::Text(name))])
        }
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
        hashes
            .iter()
            .map(|h| {
                // A record rewritten for an asker is served from those made; the real one it replaces never is.
                if let Some(b) = self.withhold.made(self.asker, h) {
                    return Ok(self.give(h, b));
                }
                if self.redaction.is_some_and(|r| r.replaced(h)) {
                    return Ok(Vec::new());
                }
                let r = self
                    .served
                    .records(std::slice::from_ref(h))?
                    .pop()
                    .unwrap_or_default();
                Ok(self.give(h, r))
            })
            .collect()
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

    fn sync_as(tree: &Tree, kept: &Records, w: &mut Withhold, asker: Option<Actor>) -> sync::Copy {
        sync_with(tree, kept, w, asker, &mut Reads::default())
    }

    /// [`sync_as`] with the thread's `reads` of records.
    fn sync_with(
        tree: &Tree,
        kept: &Records,
        w: &mut Withhold,
        asker: Option<Actor>,
        reads: &mut Reads,
    ) -> sync::Copy {
        {
            let served = Served {
                tree,
                records: kept,
            };
            let mut read = |h: &[u8]| {
                Served {
                    tree: served.tree,
                    records: served.records,
                }
                .records(&[h.to_vec()])
                .ok()
                .and_then(|mut v| v.pop())
            };
            w.prepare(tree, 1, asker, &mut read);
        }
        let mut src = Withheld {
            served: Served {
                tree,
                records: kept,
            },
            withhold: w,
            redaction: w.redaction(asker),
            asker,
            reads,
            given: Vec::new(),
        };
        let root = tree.node(tree.root()).unwrap().id();
        let mut copy = sync::Copy::default();
        copy.sync(&[root], &mut src).expect("the sync finishes");
        copy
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
        // #8109: the thread's one store of what was read of records, over all of it.
        let reads = std::cell::RefCell::new(Reads::default());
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
            let served = Served {
                tree,
                records: kept,
            };
            let mut read = |h: &[u8]| Some(kept_record(kept, tree, h));
            w.prepare(tree, version, asker, &mut read);
            let mut src = Withheld {
                served,
                withhold: w,
                redaction: w.redaction(asker),
                asker,
                reads: &mut reads.borrow_mut(),
                given: Vec::new(),
            };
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
        // One record of a thing in the building, asked for while no kind is closed, while this one is, and again.
        let ask = |w: &Withhold, tree: &Tree, kept: &Records, asker, h: &[u8]| {
            let mut src = Withheld {
                served: Served {
                    tree,
                    records: kept,
                },
                withhold: w,
                redaction: w.redaction(asker),
                asker,
                reads: &mut reads.borrow_mut(),
                given: Vec::new(),
            };
            let got = src.records(&[h.to_vec()]).unwrap().remove(0);
            assert_eq!(src.given.len(), usize::from(!got.is_empty()));
            got
        };
        let hash_of = |tree: &Tree, id: Id| {
            let h = tree.node(tree.handle(id).unwrap()).unwrap().sealed();
            h.unwrap().to_bytes()
        };
        let anyone = Some(Actor::Soul(Id::new(Scope([9; 16]), 1).unwrap()));
        let shut = Withhold::new(Closed::of(&[(kind.clone(), rule.clone())]));
        let ajar = Withhold::new(Closed::of(&[]));
        let inside = hash_of(&im.tree, floor);
        for (w, given) in [(&ajar, true), (&shut, false), (&ajar, true), (&shut, false)] {
            let got = ask(w, &im.tree, &kept, anyone, &inside);
            assert_eq!(
                !got.is_empty(),
                given,
                "the floor of a building shut or not"
            );
        }
        assert_eq!(reads.borrow().read, 1, "read once");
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
        // The token's own record, and the open thing's as rewritten for the Soul, which lists the link to the token.
        let own = hash_of(&im.tree, token);
        let tied = w.redaction(soul).unwrap().hash(open).unwrap().to_bytes();
        let both = |w: &Withhold, tree: &Tree, kept: &Records, given: bool, when: &str| {
            for h in [&own, &tied] {
                let read = reads.borrow().read;
                let got = ask(w, tree, kept, soul, h);
                assert_eq!(!got.is_empty(), given, "{when}");
                assert!(got.is_empty() || has(&got, token));
                assert_eq!(reads.borrow().read, read, "{when}: not read again");
            }
            assert!(has(&ask(w, tree, kept, creator, &own), token), "{when}");
        };
        both(&w, &im.tree, &kept, true, "in the open");
        // Two other syncs begin: each is told the top's hash, and asks for the rest after the token is put away.
        let begin = |tree: &Tree, kept: &Records, w: &Withhold, copy: &mut sync::Copy| {
            let mut src = Withheld {
                served: Served {
                    tree,
                    records: kept,
                },
                withhold: w,
                redaction: w.redaction(soul),
                asker: soul,
                reads: &mut reads.borrow_mut(),
                given: Vec::new(),
            };
            let top = src.hashes(&[root]).unwrap();
            let top = top.into_iter().map(|h| h.map(Hash::to_bytes)).collect();
            sync::Copy::compare(copy, &[root], top)
        };
        let finish =
            |tree: &Tree, kept: &Records, w: &Withhold, copy: &mut sync::Copy, mut half| {
                let mut src = Withheld {
                    served: Served {
                        tree,
                        records: kept,
                    },
                    withhold: w,
                    redaction: w.redaction(soul),
                    asker: soul,
                    reads: &mut reads.borrow_mut(),
                    given: Vec::new(),
                };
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
        let half = begin(&im.tree, &kept, &w, &mut cut);
        let last = begin(&im.tree, &kept, &w, &mut late);

        let mut hide = carried(6, building).to_vec();
        hide.push(changes(open, vec![link(7, open, other, End::First)]));
        // A field written in the same part, naming both again: the index of what fields name follows it.
        hide.push(changes(
            other,
            vec![set(203, Value::Array(vec![token.to_value()]))],
        ));
        let part = apply(&mut im.tree, &mut kept, hide);
        w.applied(&im.tree, &part);
        both(&w, &im.tree, &kept, false, "just put away");
        // The first goes on before the Soul's redaction is made again: the record it asks for is one of its current
        // redaction, older than the tree. The second goes on after, and asks for a past one.
        finish(&im.tree, &kept, &w, &mut cut, half);
        sync(&im.tree, &kept, &mut w, 2, soul, &mut before);
        sync(&im.tree, &kept, &mut w, 2, creator, &mut full);
        look(&im.tree, &before, &full, false);
        both(&w, &im.tree, &kept, false, "inside");
        finish(&im.tree, &kept, &w, &mut late, last);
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
        both(&w, &im.tree, &kept, true, "taken out again");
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

    /// #9509: a Soul's bodies, asked for by its links, are the records a whole copy of the world has that tie a body to
    /// it, which is how they were found before: one body, two, one given to another Soul, one inside a closed building,
    /// one gone, and none. Nobody else is answered with them, and a world of ten times the things is read no more.
    #[test]
    fn i9509_a_souls_bodies_are_those_a_whole_copy_of_the_world_names() {
        use replica::effects::{Body, Cause, Change, ChangeRec, Effect, Envelope, Part, Rest};
        use replica::world_model::{Audience, End};
        let soul = |n| Id::new(Scope([9; 16]), n).unwrap();
        let read = |things: usize| {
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
            // Each step's changes at a node, and the bodies the first Soul and the second then have.
            let steps = [
                (one, vec![], vec![], vec![]),
                (one, vec![tie(1, one, soul(1))], vec![one], vec![]),
                (two, vec![tie(2, two, soul(1))], vec![one, two], vec![]),
                (
                    one,
                    vec![untie(1), tie(3, one, soul(2))],
                    vec![two],
                    vec![one],
                ),
                (floor, vec![tie(4, floor, soul(2))], vec![two], vec![one]),
                (two, vec![Change::Remove { node: two }], vec![], vec![one]),
                (one, vec![untie(3)], vec![], vec![]),
            ];
            let mut cost = Vec::new();
            for (version, (node, changes, first, second)) in (1..).zip(steps) {
                if !changes.is_empty() {
                    let changes = (changes.into_iter())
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
                    let served = Served {
                        tree: &im.tree,
                        records: &kept,
                    };
                    let mut read = |h: &[u8]| Some(kept_record(&kept, &im.tree, h));
                    w.prepare(&im.tree, version, asker, &mut read);
                    let mut src = Withheld {
                        served,
                        withhold: &w,
                        redaction: w.redaction(asker),
                        asker,
                    };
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
                    let whole = sync_as(&im.tree, &kept, &mut w, Some(Actor::Soul(soul(n))));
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
                    let mut named: Vec<(Value, Vec<u8>)> = (whole.reach().unwrap().iter())
                        .filter_map(|h| whole.record(h))
                        .filter_map(|r| Some((body(r)?, r.to_vec())))
                        .collect();
                    named.sort_by_key(|(id, _)| encode(id).unwrap());
                    let mut got: Vec<(Value, Vec<u8>)> = (got.into_iter())
                        .map(|r| match r {
                            Value::Bytes(r) => (body(&r).expect("a body of its own"), r),
                            r => panic!("not a record: {r:?}"),
                        })
                        .collect();
                    got.sort_by_key(|(id, _)| encode(id).unwrap());
                    assert_eq!(got, named, "step {version}, Soul {n}: as a whole copy says");
                    let mut has: Vec<Value> = has.iter().map(|b| b.to_value()).collect();
                    has.sort_by_key(|id| encode(id).unwrap());
                    let ids: Vec<Value> = got.into_iter().map(|(id, _)| id).collect();
                    assert_eq!(ids, has, "step {version}, Soul {n}");
                }
            }
            cost
        };
        assert_eq!(read(20), read(200), "no more is read in a larger world");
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
        let given = [Arc::new(RecordRead::of(&record))];
        let mut a = BTreeMap::from([(wire::RECORDS, Value::Array(vec![Value::Bytes(record)]))]);
        names::attach_words(&mut a, &given, &|r| public_words(&library, &text, r));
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

    /// Whom a record was withheld from, and what went beside it, as each was read from its bytes before #8109.
    fn as_before(
        w: &Withhold,
        tree: &Tree,
        asker: Option<Actor>,
        record: &[u8],
    ) -> (bool, Option<[u8; 32]>, Vec<Id>) {
        let value = decode(record).map(|d| d.value);
        let (id, chunk, ties) = match &value {
            Ok(Value::Map(m)) => {
                let mut ties = m.get(&9).map(crate::closed::ends_of).unwrap_or_default();
                if let Some(fields) = m.get(&6) {
                    replica::unnamed::ids(fields, &mut |id| ties.push(id));
                }
                (
                    m.get(&1).and_then(|v| replica::effects::read_id(v).ok()),
                    !m.contains_key(&1) && m.contains_key(&10),
                    ties,
                )
            }
            _ => (None, false, Vec::new()),
        };
        let withheld = match id {
            None => !chunk,
            Some(id) if tree.handle(id).is_none() => true,
            Some(id) => {
                w.withheld(tree, asker, id) || ties.into_iter().any(|e| w.withheld(tree, asker, e))
            }
        };
        let Ok(Value::Map(m)) = value else {
            return (withheld, None, Vec::new());
        };
        let Some(Value::Map(audience)) = m.get(&5) else {
            return (withheld, None, Vec::new());
        };
        let Some(Value::Map(fields)) = m.get(&6) else {
            return (withheld, None, Vec::new());
        };
        if audience.get(&1) != Some(&Value::Uint(1)) {
            return (withheld, None, Vec::new());
        }
        let name = match fields.get(&4) {
            Some(Value::Bytes(b)) => <[u8; 32]>::try_from(b.as_slice()).ok(),
            _ => None,
        };
        let words = fields.values().filter_map(replica::audience::reference);
        (withheld, name, words.collect())
    }

    /// #8109: a record is read from its bytes once, whoever asks and however often, and what is read says of every
    /// record of a world, for every asker, what three readings of it said.
    #[test]
    fn a_record_is_read_once_and_says_what_three_readings_said() {
        let (tree, kept, mut w, _) = world_of(400, true);
        let soul = |n| Some(Actor::Soul(Id::new(Scope([9; 16]), n).unwrap()));
        let creator = Some(Actor::Creator(Id::new(Scope([9; 16]), 2).unwrap()));
        let mut reads = Reads::default();
        let full = sync_with(&tree, &kept, &mut w, creator, &mut reads);
        let all = full.reach().unwrap();
        assert!(all.len() > 400);
        assert_eq!(reads.read, all.len(), "each record once");
        for asker in [creator, creator, Some(Actor::World)] {
            sync_with(&tree, &kept, &mut w, asker, &mut reads);
        }
        assert_eq!(reads.read, all.len(), "and never again");
        // A Soul's copy has the records rewritten for it besides.
        sync_with(&tree, &kept, &mut w, soul(1), &mut reads);
        let made = reads.read - all.len();
        assert!((1..20).contains(&made), "{made} rewritten");
        sync_with(&tree, &kept, &mut w, soul(3), &mut reads);
        sync_with(&tree, &kept, &mut w, None, &mut reads);
        assert!(reads.read <= all.len() + 2 * made, "alike for both");

        let (mut withheld, mut named) = (0, 0);
        let odd: [&[u8]; 3] = [b"", b"\xff", &[0xa0]];
        let records = all.iter().map(|h| full.record(h).unwrap()).chain(odd);
        for record in records {
            let read = RecordRead::of(record);
            for asker in [None, creator, Some(Actor::World), soul(1)] {
                let (kept_from, name, words) = as_before(&w, &tree, asker, record);
                assert_eq!(w.withholds_record(&tree, asker, &read), kept_from);
                assert_eq!((read.name, &read.words), (name, &words));
                withheld += usize::from(kept_from);
                named += usize::from(name.is_some());
            }
        }
        assert!(
            withheld > 12 && named > 0,
            "{withheld} withheld, {named} named"
        );
    }
}
