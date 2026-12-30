//! #11034: a Soul that leaves the world and comes back wears what it wore, also from another computer and after the
//! world started anew; one that never chose is born as ever; a body the world no longer has is said.

use super::*;
use replica::ids::Minter;
use sim::text::Store;
use skills::wear::{LOOK, LOOK_VERB};
use worldd::answers::{Event, JOIN, JOIN_BODY, JOIN_LOOK, LEAVE};

const DRESSED: &str = r##"{"hair":"mohawk","hair1":"#2f6fd0","height":1.5}"##;

/// Open ground, where a body of every size has room.
fn open_ground() -> Vec3 {
    Vec3::new(-35_000_000, 0, 30_000_000)
}

/// The words' two disks and the log, as the world's folder holds them from one start to the next.
#[derive(Clone)]
struct Folder {
    log: Mem,
    words: (Mem, Mem),
}

impl Folder {
    fn new() -> Folder {
        Folder {
            log: Mem::with(Vec::new()),
            words: (Mem::default(), Mem::default()),
        }
    }

    fn text(&self) -> Arc<Store> {
        let minter = Minter::new(worldd::words::scope(LINEAGE));
        Arc::new(Store::open_mem(self.words.0.clone(), self.words.1.clone(), minter).unwrap())
    }

    /// A start of the world on this folder, its catalogue `catalogue`. Ada's client goes on after `sent` acts: on
    /// another computer it knows nothing else of what was before.
    fn start(&self, tag: &str, catalogue: Catalogue, sent: u64) -> (Run, Client, Client) {
        self.start_at(open_ground(), tag, catalogue, sent)
    }

    /// The same, with Souls arriving at `arrival`.
    fn start_at(
        &self,
        arrival: Vec3,
        tag: &str,
        catalogue: Catalogue,
        sent: u64,
    ) -> (Run, Client, Client) {
        let wearing = Wearing {
            catalogue,
            born: BTreeMap::new(),
            looks: BTreeMap::new(),
        };
        let (mut cfg, started) = config(wearing, arrival, false);
        cfg.text = Some(self.text());
        let (run, mut a, b) = serve_config(tag, (cfg, started), ada(), self.log.clone());
        a.2 = sent;
        (run, a, b)
    }
}

/// What `soul`'s body wears: its body's hash and its look.
fn wears(run: &Run, soul: Id) -> (Option<Value>, Option<Value>) {
    let r = run.replayed();
    let t = r.tree();
    let body = body_of(&r, soul).expect("it is in the world");
    let node = t.node(t.handle(body).unwrap()).unwrap();
    let field = |f: u64| node.fields().get(&f).cloned();
    (field(BODY), field(LOOK))
}

fn bytes(b: &[u8]) -> Option<Value> {
    Some(Value::Bytes(b.to_vec()))
}

/// The intents of `verb` the log holds with their answers, as the world recorded them.
fn recorded(run: &Run, verb: &str) -> Vec<Value> {
    let mut out = Vec::new();
    for part in run.log() {
        let Some(Value::Array(rows)) = part.rest.get(&answers::ANSWERED) else {
            continue;
        };
        for row in rows {
            let Value::Map(m) = row else { continue };
            let Some(intent) = m.get(&5) else { continue };
            if Intent::read(&encode(intent).unwrap()).is_ok_and(|i| i.verb.as_str() == verb) {
                out.push(intent.clone());
            }
        }
    }
    out
}

fn directory(run: &Run, text: &str) {
    let (reply, _) = channel();
    let d = worldd::directory::Directory::read(text);
    run.world
        .events
        .send(Event::Directory(Box::new((d, reply))))
        .unwrap();
}

fn grant(soul: Id) -> String {
    let scope = replica::encode::to_hex(&soul.scope().0);
    format!("soul-{scope}-{}", soul.counter())
}

#[test]
fn it_comes_back_in_its_look_also_after_a_new_start_and_nobody_else_does() {
    let folder = Folder::new();
    let (run, mut a, mut b) = folder.start("back-look", catalogue(), 0);
    a.act(JOIN, Some("Ada")).unwrap();
    b.act(JOIN, Some("Bo")).unwrap();
    // One that never chose comes back as it was born.
    a.act(LEAVE, None).unwrap();
    a.act(JOIN, Some("Ada")).unwrap();
    assert_eq!(wears(&run, ada()), (None, None));
    a.act(LOOK_VERB, Some(DRESSED)).unwrap();
    a.act(LEAVE, None).unwrap();
    b.act(LEAVE, None).unwrap();
    a.act(JOIN, Some("Ada")).unwrap();
    b.act(JOIN, Some("Bo")).unwrap();
    assert_eq!(wears(&run, ada()), (None, bytes(DRESSED.as_bytes())));
    assert_eq!(wears(&run, bo()), (None, None), "Bo gets nothing of Ada's");
    let join = Intent::read(&encode(recorded(&run, JOIN).last().unwrap()).unwrap()).unwrap();
    assert_eq!(join.actor, Actor::Soul(bo()));
    assert!(!join.parameters.contains_key(&JOIN_LOOK));
    // Its body is as tall as its look says: a wear is judged against that body, and is not stale.
    a.act(VERB, Some("tall-walker")).unwrap();
    a.act(LEAVE, None).unwrap();
    let sent = a.2;
    run.stop();
    let (run, mut a, _) = folder.start("back-look-2", catalogue(), sent);
    a.act(JOIN, Some("Ada")).unwrap();
    assert_eq!(
        wears(&run, ada()),
        (bytes(&hash(TALL)), None),
        "what it wore last"
    );
    run.stop();
    // The records are among the words, and nothing in the log names one: so nothing a fork, a template or an export is
    // made from does.
    let scope = worldd::worn::scope(LINEAGE).0;
    let named = |m: &Mem| (m.0.lock().unwrap().bytes.windows(16)).any(|w| w == scope);
    assert!(named(&folder.words.0) && !named(&folder.log));
}

#[test]
fn it_comes_back_in_its_body_and_the_recorded_join_births_the_same_one() {
    let folder = Folder::new();
    let (run, mut a, _) = folder.start("back-body", catalogue(), 0);
    a.act(JOIN, Some("Ada")).unwrap();
    a.act(VERB, Some("big-floater")).unwrap();
    a.act(LEAVE, None).unwrap();
    let sent = a.2;
    run.stop();
    let (run, mut a, _) = folder.start("back-body-2", catalogue(), sent);
    a.act(JOIN, Some("Ada")).unwrap();
    assert_eq!(wears(&run, ada()), (bytes(&hash(LARGE)), None));
    // Born at that body's size: another wear is judged against it, and a look is refused as to any worn body.
    assert_eq!(
        a.act(LOOK_VERB, Some(DRESSED)),
        Err("look.wears-body".to_owned())
    );
    a.act(VERB, Some("tiny-sprite")).unwrap();
    // The recorded join alone, in a world that remembers nothing, births the same body.
    let join = recorded(&run, JOIN).pop().unwrap();
    let read = Intent::read(&encode(&join).unwrap()).unwrap();
    assert_eq!(
        read.parameters.get(&JOIN_BODY),
        bytes(&hash(LARGE)).as_ref()
    );
    run.stop();
    let (fresh, mut a, _) = Folder::new().start("back-body-3", catalogue(), 0);
    assert_eq!(
        answer_of(&a.raw(&encode(&join).unwrap())).map(|e| e.len()),
        Ok(1)
    );
    assert_eq!(wears(&fresh, ada()), (bytes(&hash(LARGE)), None));
    fresh.stop();
}

/// #11615: the way out of one of the world's bodies: it leaves, and its join carries a look ([`JOIN_LOOK`]) and no body
/// ([`JOIN_BODY`] of no bytes). It is born a person then, whatever it left in and whatever body the world names for it,
/// and its new body's node never held a body's hash; a world started again on this folder has it so. A look its owner
/// paired it with goes before the one the join carries, and the wanted one is put on over that.
#[test]
fn it_leaves_a_body_and_joins_as_a_person_by_the_look_its_join_carries() {
    let as_a_person = |sent: u64| {
        let expiry = answers::now() + 60_000_000;
        let plain = intent(ada(), sent, JOIN, Some("Ada"), expiry);
        let mut join = Intent::read(&plain).unwrap();
        let look = Value::Bytes(DRESSED.as_bytes().to_vec());
        join.parameters.insert(JOIN_LOOK, look);
        join.parameters.insert(JOIN_BODY, Value::Bytes(Vec::new()));
        encode(&join.to_value()).unwrap()
    };
    let person = (None, bytes(DRESSED.as_bytes()));
    for named in [false, true] {
        let folder = Folder::new();
        let start = |tag: &str, sent: u64| {
            let born = named.then(|| (ada(), hash(TALL)));
            let wearing = Wearing {
                catalogue: catalogue(),
                born: born.into_iter().collect(),
                looks: BTreeMap::new(),
            };
            let (mut cfg, started) = config(wearing, open_ground(), false);
            cfg.text = Some(folder.text());
            let (run, mut a, _) = serve_config(tag, (cfg, started), ada(), folder.log.clone());
            a.2 = sent;
            (run, a)
        };
        let (run, mut a) = start(&format!("person-{named}"), 0);
        a.act(JOIN, Some("Ada")).unwrap();
        a.act(VERB, Some("big-floater")).unwrap();
        a.act(LEAVE, None).unwrap();
        a.2 += 1;
        assert_eq!(answer_of(&a.raw(&as_a_person(a.2))).map(|e| e.len()), Ok(1));
        assert_eq!(wears(&run, ada()), person, "named {named}");
        let body = body_of(&run.replayed(), ada()).unwrap();
        let sent = a.2;
        run.stop();
        // Started again, its body is its look's; and it comes and goes in that look from now on.
        let (run, mut a) = start(&format!("person-{named}-2"), sent);
        let short = skills::wear::look_build(DRESSED.as_bytes());
        assert_eq!(run.started().get(&body), Some(&short));
        a.act(LEAVE, None).unwrap();
        a.act(JOIN, Some("Ada")).unwrap();
        assert_eq!(wears(&run, ada()), person, "named {named}, once more");
        run.stop();
    }
    // Paired with a look: that one first, then the wanted one over it.
    let folder = Folder::new();
    let (run, mut a, _) = folder.start("person-paired", catalogue(), 0);
    let paired = r#"{"hair":"bob"}"#;
    let hex = replica::encode::to_hex(paired.as_bytes());
    directory(&run, &format!("look {} {hex}\n", grant(ada())));
    a.act(JOIN, Some("Ada")).unwrap();
    a.act(VERB, Some("big-floater")).unwrap();
    a.act(LEAVE, None).unwrap();
    a.2 += 1;
    assert_eq!(answer_of(&a.raw(&as_a_person(a.2))).map(|e| e.len()), Ok(1));
    assert_eq!(wears(&run, ada()), (None, bytes(paired.as_bytes())));
    a.act(LOOK_VERB, Some(DRESSED)).unwrap();
    assert_eq!(wears(&run, ada()), person);
    run.stop();
}

/// The words of a join's receipt that says it is not what the Soul left in ([`worldd::worn::GONE`]).
fn gone(frame: &[u8]) -> String {
    let Value::Map(m) = decode(frame).unwrap().value else {
        panic!("a frame")
    };
    let Some(Value::Map(answer)) = m.get(&2) else {
        panic!("an answer")
    };
    assert_eq!(
        answer.get(&11),
        Some(&Value::Array(vec![Value::Text(name(worldd::worn::GONE))]))
    );
    let Some(Value::Bytes(said)) = answer.get(&8) else {
        panic!("no words: {answer:?}")
    };
    String::from_utf8(said.clone()).unwrap()
}

/// Where Souls arrive has no room for the body it left in, as far as a birth looks: it is born in the usual size with its
/// look, and told so. It was refused at every join, for good (#11088's reader found it).
#[test]
fn a_body_with_no_room_where_souls_arrive_keeps_nobody_out() {
    let folder = Folder::new();
    let hex = replica::encode::to_hex(br#"{"hair":"bob","height":1.9}"#);
    let paired = format!("look {} {hex}\n", grant(ada()));
    let (run, mut a, _) = folder.start("back-tight", catalogue(), 0);
    directory(&run, &paired);
    a.act(JOIN, Some("Ada")).unwrap();
    a.act(VERB, Some("big-floater")).unwrap();
    a.act(LEAVE, None).unwrap();
    let sent = a.2;
    run.stop();
    let (run, mut a, mut b) = folder.start_at(LANES, "back-tight-2", catalogue(), sent);
    directory(&run, &paired);
    let frame = a.sent(JOIN, Some("Ada"));
    let born = answer_of(&frame).map(|e| e.len());
    assert_eq!(born, Ok(1), "it is in the world");
    let said = gone(&frame);
    println!("{said}");
    assert!(said.contains("big-floater") && said.contains("your look in the usual size"));
    let look = (None, bytes(br#"{"hair":"bob"}"#));
    assert_eq!(wears(&run, ada()), look);
    // So it is as it comes again, with nothing more to say.
    a.act(LEAVE, None).unwrap();
    a.act(JOIN, Some("Ada")).unwrap();
    assert_eq!(wears(&run, ada()), look);
    // One the join itself names keeps nobody out either.
    b.2 += 1;
    let bytes = intent(b.1, b.2, JOIN, Some("Bo"), answers::now() + 60_000_000);
    let mut join = Intent::read(&bytes).unwrap();
    join.parameters
        .insert(JOIN_BODY, Value::Bytes(hash(LARGE).to_vec()));
    let frame = b.raw(&encode(&join.to_value()).unwrap());
    assert_eq!(answer_of(&frame).map(|e| e.len()), Ok(1));
    assert!(gone(&frame).contains("in the usual body"));
    assert_eq!(wears(&run, bo()), (None, None));
    run.stop();
}

#[test]
fn a_body_the_world_lost_meanwhile_is_said_with_the_join() {
    let folder = Folder::new();
    let (run, mut a, _) = folder.start("back-gone", catalogue(), 0);
    a.act(JOIN, Some("Ada")).unwrap();
    a.act(VERB, Some("big-floater")).unwrap();
    a.act(LEAVE, None).unwrap();
    let sent = a.2;
    run.stop();
    let fewer = Catalogue::read(&format!(
        r#"{{"format": "souls/bodies/1", "bodies": [
          {{"preset": "tiny-sprite", "hash": "{SMALL}", "size": "small", "height": 900}}]}}"#
    ))
    .unwrap();
    let (run, mut a, _) = folder.start("back-gone-2", fewer, sent);
    let frame = a.sent(JOIN, Some("Ada"));
    assert_eq!(
        answer_of(&frame).map(|e| e.len()),
        Ok(1),
        "it is in the world"
    );
    let said = gone(&frame);
    println!("{said}");
    assert!(said.contains("big-floater") && said.contains("; next: "));
    assert_eq!(wears(&run, ada()), (None, None), "born as a new Soul is");
    // What it takes now is what it comes back in.
    a.act(VERB, Some("tiny-sprite")).unwrap();
    a.act(LEAVE, None).unwrap();
    a.act(JOIN, Some("Ada")).unwrap();
    assert_eq!(wears(&run, ada()), (bytes(&hash(SMALL)), None));
    run.stop();
}

#[test]
fn an_owners_newer_look_goes_first_and_a_retired_souls_record_is_erased() {
    let folder = Folder::new();
    let text = |f: &Folder| f.words.0.0.lock().unwrap().bytes.clone();
    let holds = |b: &[u8]| b.windows(DRESSED.len()).any(|w| w == DRESSED.as_bytes());
    let line = |look: &str| {
        let hex = replica::encode::to_hex(look.as_bytes());
        format!("look {} {hex}\n", grant(ada()))
    };
    let (first, newer) = (r#"{"hair":"bob","height":1.9}"#, r#"{"hair":"long"}"#);
    let (run, mut a, mut b) = folder.start("back-owner", catalogue(), 0);
    directory(&run, &line(first));
    a.act(JOIN, Some("Ada")).unwrap();
    assert_eq!(wears(&run, ada()), (None, bytes(first.as_bytes())));
    // Born as tall as the look it was paired with: a wear at once is not stale (it was, before).
    a.act(VERB, Some("tiny-sprite")).unwrap();
    a.act(LEAVE, None).unwrap();
    a.act(JOIN, Some("Ada")).unwrap();
    assert_eq!(
        wears(&run, ada()),
        (bytes(&hash(SMALL)), None),
        "its own choice since"
    );
    a.act(LEAVE, None).unwrap();
    directory(&run, &line(newer));
    a.act(JOIN, Some("Ada")).unwrap();
    assert_eq!(
        wears(&run, ada()),
        (None, bytes(newer.as_bytes())),
        "its owner's, since it left"
    );
    a.act(LOOK_VERB, Some(DRESSED)).unwrap();
    a.act(LEAVE, None).unwrap();
    b.act(JOIN, Some("Bo")).unwrap();
    b.act(VERB, Some("tall-walker")).unwrap();
    b.act(LEAVE, None).unwrap();
    assert!(holds(&text(&folder)), "kept in the world's words");
    directory(&run, &format!("retired {}\n", grant(ada())));
    assert_eq!(a.act(JOIN, Some("Ada")), Err("soul-retired".to_owned()));
    for _ in 0..400 {
        if !holds(&text(&folder)) {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(!holds(&text(&folder)), "no byte of it stays");
    b.act(JOIN, Some("Bo")).unwrap();
    assert_eq!(wears(&run, bo()), (bytes(&hash(TALL)), None), "Bo's stays");
    // Retired while it is in the world: it is taken out, and nothing is kept.
    b.act(VERB, Some("tiny-sprite")).unwrap();
    let written = text(&folder).len();
    directory(&run, &format!("retired {}\n", grant(bo())));
    for _ in 0..400 {
        if body_of(&run.replayed(), bo()).is_none() {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(body_of(&run.replayed(), bo()).is_none(), "it has left");
    assert_eq!(text(&folder).len(), written, "nothing is written of it");
    run.stop();
}
