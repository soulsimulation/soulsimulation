//! #9983: one who leaves a build and holds a standing part that is not braced yet lays it down first, as any holder. Where
//! there is no room for that, its leave waits while the others bring what braces the part, it is told so, and it goes
//! then: the part never comes down.
use super::*;
use replica::world_model::show;
use sim::activity::carry::grips;
use std::collections::BTreeSet;
use worldd::engine::holds_on;

const SHADE: (&str, &str) = (
    "carpentry/shade_site.json",
    "0ce3c7fc5d626e057225dfc611ae974be32f98092a1d3c855c226ca6ea032444",
);
const BRACING: &str = "member.leave-bracing";
/// The places of the standing parts, in both plans.
const STANDING: [u64; 2] = [1, 2];

/// A standing part in its place: the crew that holds it up, and the one who does.
#[derive(Clone, Copy, Debug)]
struct Held {
    place: u64,
    part: Id,
    crew: Id,
    body: Id,
}

/// A build whose two standing parts are up, each held by one of the four who joined.
struct Up {
    b: Building,
    held: [Held; 2],
    structure: sim::structure::Structure,
}

/// Every crew of the world and what it holds.
fn holds(t: &replica::tree::Tree) -> Vec<(Id, sim::activity::carry::grips::Holds)> {
    let nodes = t.to_state().nodes;
    let crews = nodes
        .iter()
        .filter(|(_, n)| n.kind.as_str().starts_with("mars:carry_activity@"));
    crews
        .filter_map(|(id, _)| Some((*id, holds_on(t, *id)?)))
        .collect()
}

fn until(w: &Seeded, what: &str, secs: u64, mut done: impl FnMut() -> bool) {
    // A world served again runs on the machine's clock.
    let (from, began) = (world_tick(w), Instant::now());
    let on = || match clock_of(&w.dir) {
        Some(_) => world_since(w, from),
        None => began.elapsed(),
    };
    while !done() {
        assert!(on() < Duration::from_secs(secs), "{what}: not in {secs} s");
        pass(w, Duration::from_millis(250));
    }
    eprintln!("#9983 {what} after {:?}", on());
}

impl Up {
    /// `before`: what the creator changes of the loose stock before anybody joins, by the place each lies there for.
    fn build(
        tag: &str,
        (file, hash): (&str, &str),
        before: impl FnOnce(&Seeded, &BTreeMap<String, Id>) -> Vec<Op>,
    ) -> Up {
        let kinds = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
        let plan = pinned(&kinds.join(file), hash);
        let slots = plan.get("slots").unwrap().obj().unwrap();
        let b = building(
            tag,
            (file, slots),
            |_| (),
            None,
            |w, stock, _, edit| {
                let ops = before(w, stock);
                if !ops.is_empty() {
                    edit(&ops);
                }
            },
        );
        let content = json::Value::Obj(seeded_entries(&b.w));
        let structure = sim::structure::Structure::from_entries(&content);
        let mut held = Vec::new();
        until(&b.w, "both stand", 240, || {
            let live = served_copy(&b.w).0;
            let t = live.tree();
            held = holds(t)
                .into_iter()
                .filter_map(|(crew, h)| {
                    let at = |k: &u64| in_slot(t, b.site, *k) == Some(h.load);
                    let place = STANDING.into_iter().find(at)?;
                    let [one] = h.holds.as_slice() else {
                        return None;
                    };
                    let (part, body) = (h.load, one.body);
                    (h.phase == grips::HELD).then_some(Held {
                        place,
                        part,
                        crew,
                        body,
                    })
                })
                .collect();
            held.len() == 2
        });
        let held = [held[0], held[1]];
        eprintln!("#9983 {tag}: {held:?}");
        Up { b, held, structure }
    }

    fn hand(&mut self, body: Id) -> &mut Hand {
        let w = &self.b.w;
        let mut crew = self.b._crew.iter_mut();
        crew.find(|h| body_of(w, h.soul) == body).unwrap()
    }

    /// The two who hold nothing.
    fn free(&self) -> Vec<Id> {
        let all = self.b._crew.iter().map(|h| body_of(&self.b.w, h.soul));
        all.filter(|b| self.held.iter().all(|h| h.body != *b))
            .collect()
    }

    fn asks_to_leave(&mut self, body: Id) {
        let parent = self.b.parent;
        self.hand(body)
            .send("activity:leave", parent, BTreeMap::new());
    }

    /// Each of the two who hold nothing leaves, or joins again: at once.
    fn free_ones(&mut self, verb: &str, who: &[Id]) {
        let parent = self.b.parent;
        for body in who {
            let got = self.hand(*body).act(verb, parent, BTreeMap::new());
            assert_eq!(got.kind, 1, "{verb}: {got:?}");
        }
    }

    /// The empty places whose parts brace `one`'s part.
    fn need(&self, one: Held) -> BTreeSet<u64> {
        let live = served_copy(&self.b.w).0;
        self.structure.to_brace(live.tree(), self.b.site, one.place)
    }

    /// Waits until `one` is no member any more; `look` sees the tree each quarter of a second until then.
    fn gone(&self, one: Held, secs: u64, look: impl Fn(&replica::tree::Tree)) {
        until(&self.b.w, "the holder has left", secs, || {
            let live = served_copy(&self.b.w).0;
            let t = live.tree();
            look(t);
            let node = t.node(t.handle(self.b.parent).unwrap()).unwrap();
            let build = replica::activity::Node::from_fields(node.fields()).unwrap();
            build.members.iter().all(|m| m.body != one.body)
        });
    }

    /// Fails unless both standing parts are in their places.
    fn both_stand(&self, t: &replica::tree::Tree) {
        for h in &self.held {
            assert_eq!(in_slot(t, self.b.site, h.place), Some(h.part), "{h:?}");
        }
    }

    /// The reasons the world told `node` since part `from` of the log, each once in a row, in order.
    fn told(&self, node: Id, from: usize) -> Vec<String> {
        let said = waits_since(&self.b.w, from, node);
        eprintln!("#9983 {} was told {said:?}", show(node));
        let mut names: Vec<String> = said.into_iter().map(|(_, s)| s.name).collect();
        names.retain(|n| !n.is_empty());
        names.dedup();
        names
    }

    fn stock_of(&self, slot: u64) -> Option<Id> {
        in_slot(served_copy(&self.b.w).0.tree(), self.b.site, slot)
    }
}

/// One of the two holders asks to leave while all four are there. With `restart`, the world goes down with that leave
/// waiting and a part in two others' hands.
fn braced_first(tag: &str, plan: (&str, &str), restart: bool) {
    let mut up = Up::build(tag, plan, |_, _| Vec::new());
    let one = up.held[0];
    let need = up.need(one);
    assert!(!need.is_empty(), "nothing braces it yet");
    let since = logged_all(&up.b.w).len();
    up.asks_to_leave(one.body);
    if restart {
        until(&up.b.w, "a part is in hand", 60, || {
            let live = served_copy(&up.b.w).0;
            let t = live.tree();
            // A part being carried is its crew's, a standing one the site's.
            let whose = |part: Id| t.node(t.handle(part).unwrap()).unwrap().parent();
            holds(t)
                .iter()
                .any(|(crew, h)| h.phase == grips::CARRY && whose(h.load) == Some(*crew))
        });
        assert_eq!(up.told(one.crew, since), [BRACING]);
        let tick = world_tick(&up.b.w);
        drop((up.b._server, up.b.opener, up.b._crew));
        CLOCKS.lock().unwrap().remove(&up.b.w.dir);
        CLOCKED.lock().unwrap().remove(&up.b.socket);
        let server = super::super::deck_kinds::member_part::restart_on_time(&up.b.w, tick);
        server.line("listening ", 120);
        let socket = up.b.w.dir.with_file_name("r");
        let w = &up.b.w;
        let hands = [0, 1, 2, 3].map(|n| Hand::new(&socket, w, w.souls[n]));
        up.b = Building {
            _server: server,
            opener: Hand::new(&socket, w, w.souls[4]),
            _crew: hands,
            w: up.b.w,
            site: up.b.site,
            parent: up.b.parent,
            socket,
            author: up.b.author,
        };
    }
    up.gone(one, 110, |t| up.both_stand(t));
    let still = up.need(one);
    assert!(still.is_empty(), "it went before {still:?} were in");
    assert!(need.iter().all(|k| up.stock_of(*k).is_some()));
    // Its crew was told that one reason and no other, in words that name the part; the build none of it.
    assert_eq!(up.told(one.crew, since), [BRACING]);
    let (_, first) = &waits_since(&up.b.w, since, one.crew)[0];
    assert!(first.words.contains(&show(one.part)), "{first:?}");
    let build = up.told(up.b.parent, since);
    let of_it = |n: &String| n == BRACING || n.starts_with("laydown.");
    assert!(!build.iter().any(of_it), "{build:?}");
    if !restart {
        let got = socket_end(&mut up.hand(one.body).s);
        assert_eq!(got.kind, 1, "{got:?}");
    }
}

#[test]
fn i9983_a_frames_holder_leaves_once_the_others_have_braced_it() {
    braced_first("leave-braces", DECK, false);
}

#[test]
fn i9983_a_shades_holder_leaves_once_the_others_have_braced_its_bent() {
    braced_first("leave-braces-shade", SHADE, false);
}

/// The leave that waits and the beam on its way in outlive the world's end.
#[test]
fn i9983_a_holders_leave_waits_on_over_a_restart_while_the_others_brace_its_frame() {
    braced_first("leave-braces-again", DECK, true);
}

/// The two who hold nothing leave, at once, and then a holder asks: two cannot brace its frame, and it cannot be laid
/// down here. The two join again: the build goes on, and the holder is told that instead and leaves.
#[test]
fn i9983_a_holder_with_no_room_to_lay_its_frame_down_leaves_once_enough_have_joined() {
    let mut up = Up::build("leave-braces-joins", DECK, |_, _| Vec::new());
    let (one, free) = (up.held[0], up.free());
    up.free_ones("activity:leave", &free);
    let since = logged_all(&up.b.w).len();
    up.asks_to_leave(one.body);
    let room = "laydown.no-room";
    until(&up.b.w, "there is no room", 60, || {
        said_on(&up.b.w, up.b.parent).is_some_and(|s| s.name == room)
    });
    assert_eq!(up.told(one.crew, since), [room]);
    up.free_ones("activity:join", &free);
    up.gone(one, 100, |t| up.both_stand(t));
    assert!(up.need(one).is_empty());
    assert_eq!(up.told(one.crew, since), [room, BRACING]);
    let build = said_on(&up.b.w, up.b.parent);
    assert!(build.as_ref().is_none_or(|s| s.name != room), "{build:?}");
    let got = socket_end(&mut up.hand(one.body).s);
    assert_eq!(got.kind, 1, "{got:?}");
}

/// Leaves only the frames and `beams` of the beams, these far off, so that there is room to lay a frame down.
fn frames_and(beams: i64, w: &Seeded, stock: &BTreeMap<String, Id>) -> Vec<Op> {
    let mut far = 0;
    let ops = stock.iter().filter(|(s, _)| !s.starts_with("frame"));
    ops.map(|(s, id)| {
        let node = Ref::Node(*id);
        if !s.starts_with("beam") || far == beams {
            return Op::Remove { node };
        }
        far += 1;
        let (x, z) = (testworld::SITE_X - 5_500 - 500 * far, testworld::YARD_Z);
        Op::Move {
            node,
            at: Spot {
                slot: None,
                position: Vec3::new(x * 1000, 0, z * 1000),
                orientation: Quat::IDENTITY,
                support: Support::Surface {
                    surface: w.ground,
                    height: 0,
                },
            },
        }
    })
    .collect()
}

/// `one` asks to leave where there is room to lay its frame down: that happens as it always did. From its ask on nobody
/// is sent to what lies there, begins to carry it or takes it up while it is a member, and it is told of no wait for the
/// others.
fn laid_down_first(mut up: Up) {
    let one = up.held[0];
    let since = logged_all(&up.b.w).len();
    let at_work: BTreeSet<u64> = worked_on(&up.b.w, up.b.site).into_iter().collect();
    up.asks_to_leave(one.body);
    up.gone(one, 60, |t| {
        for (crew, h) in holds(t) {
            let frames = up.held.map(|x| x.part);
            assert!(frames.contains(&h.load), "{} took {h:?}", show(crew));
        }
        let now = worked_on(&up.b.w, up.b.site);
        assert!(now.iter().all(|k| at_work.contains(k)), "{now:?} begun");
        // Once it is out, the three go on with what lies there.
        let (mut n, mut sent) = (0, None);
        served_copy_by(&up.b.w, &mut |copy, p| {
            n += 1;
            let build = copy.tree().handle(up.b.parent);
            let node = build.and_then(|h| copy.tree().node(h));
            let build = node.and_then(|n| replica::activity::Node::from_fields(n.fields()).ok());
            let there = build.is_some_and(|b| b.members.iter().any(|m| m.body == one.body));
            if n <= since || !there || sent.is_some() {
                return;
            }
            let events = (p.effects.iter())
                .flat_map(|e| e.events.iter().flatten().map(|v| (v, e.envelope.at)));
            let mut steps = events.filter(|(v, _)| v.name.as_str() == "souls:member-step");
            sent = steps.next().map(|(v, at)| (v.clone(), at));
        });
        assert!(sent.is_none(), "somebody was sent: {sent:?}");
    });
    let told = up.told(one.crew, since);
    assert!(!told.iter().any(|n| n == BRACING), "{told:?}");
    assert_eq!(up.stock_of(one.place), None);
    let got = socket_end(&mut up.hand(one.body).s);
    assert_eq!(got.kind, 1, "{got:?}");
}

/// All four are there, the beams that brace the frames lie ready, and there is room to lay one down: that comes first.
#[test]
fn i9983_where_there_is_room_a_holder_lays_its_frame_down_although_the_others_could_brace_it() {
    laid_down_first(Up::build("leave-braces-room", DECK, |w, stock| {
        frames_and(4, w, stock)
    }));
}

/// One beam lies ready for the four places that brace the frames, all of which take its kind: with it in, the frame
/// would neither stand by itself nor could it be laid down any more.
#[test]
fn i9983_with_one_beam_for_four_places_a_holder_lays_its_frame_down_and_leaves() {
    laid_down_first(Up::build("leave-braces-one", DECK, |w, stock| {
        frames_and(1, w, stock)
    }));
}

/// Only the frames and the beams lie there, the beams far off, so there is room to lay a frame down. The two who hold
/// nothing leave, a holder asks, and as its frame turns down the two join again: enough to brace it, and too late. It
/// comes all the way down, nobody picks up a beam meanwhile, and the holder goes.
#[test]
fn i9983_a_frame_on_its_way_down_comes_down_although_enough_have_joined() {
    let mut up = Up::build("leave-braces-down", DECK, |w, stock| {
        frames_and(4, w, stock)
    });
    let (one, free) = (up.held[0], up.free());
    up.free_ones("activity:leave", &free);
    up.asks_to_leave(one.body);
    let turning =
        |t: &replica::tree::Tree| holds_on(t, one.crew).is_none_or(|h| h.phase != grips::HELD);
    until(&up.b.w, "the frame turns down", 60, || {
        turning(served_copy(&up.b.w).0.tree())
    });
    let since = logged_all(&up.b.w).len();
    up.free_ones("activity:join", &free);
    up.gone(one, 60, |t| {
        for (crew, h) in holds(t) {
            let frames = up.held.map(|x| x.part);
            assert!(frames.contains(&h.load), "{} took {h:?}", show(crew));
        }
    });
    let told = up.told(one.crew, since);
    assert!(!told.iter().any(|n| n == BRACING), "{told:?}");
    let live = served_copy(&up.b.w).0;
    let t = live.tree();
    let frame = t.node(t.handle(one.part).unwrap()).unwrap();
    assert_eq!((frame.parent(), frame.slot()), (Some(up.b.w.ground), None));
}

/// Nothing to brace the frames with lies there: all four are there and a holder's leave is met as it always was, its
/// frame laid down first, within a minute.
#[test]
fn i9983_with_nothing_to_brace_it_a_holder_lays_its_frame_down_and_leaves() {
    laid_down_first(Up::build("leave-braces-none", DECK, |w, stock| {
        frames_and(0, w, stock)
    }));
}
