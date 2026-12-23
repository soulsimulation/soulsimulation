//! #9833: what a world's archive holds after two processes of the same world wrote it: the one before (`old`), which
//! went on after the other (`new`) had taken the world over from their last common part. Prints what each was told and
//! what a rebuild from the store alone gives.

use archive::{Archiver, Base, fetch, restore, script, state_hash};
use directoryd::directory::store::{Memory, Object, R, Store, When};
use replica::effects::{Header, Refusal};
use replica::encode::Name;
use replica::ids::{Id, Version};
use sim::checkpoint::{Blobs, Checkpoints};

/// The parts both have.
const COMMON: u64 = 60;

/// A store as a served world's archiver writes it: a public file that is there already is written over, an object of the
/// archive never.
struct Mirrored(Memory);
impl Store for Mirrored {
    fn get(&self, key: &str) -> R<Option<Object>> {
        self.0.get(key)
    }
    fn list(&self, prefix: &str) -> R<Vec<String>> {
        self.0.list(prefix)
    }
    fn put(&self, key: &str, bytes: &[u8], when: When) -> R<String> {
        match self.0.put(key, bytes, when) {
            Err(e) if e.name == "precondition-failed" && when == When::Absent && !key.starts_with("archive/") => {
                let old = self.0.get(key)?.expect("it is there");
                self.0.put(key, bytes, When::Is(&old.etag))
            }
            out => out,
        }
    }
    fn delete(&self, key: &str) -> R<()> {
        self.0.delete(key)
    }
}

struct Life {
    header: Header,
    root: Id,
    kind: Name,
    base: Option<Base>,
    parts: Vec<Vec<u8>>,
    common: usize,
    hash: String,
}

/// A world whose first [`COMMON`] ticks are the same in every life; after them `movers` bodies step in each.
fn life(name: &str, fork: bool, movers: usize) -> Life {
    let made = std::rc::Rc::new(std::cell::RefCell::new(Vec::<Vec<u8>>::new()));
    let logged = std::rc::Rc::clone(&made);
    let logger = Box::new(move |b: &[u8]| logged.borrow_mut().push(b.to_vec()));
    let mut w = script::world(1, 2, Some(logger));
    let base = fork.then(|| {
        let folder = std::env::temp_dir().join(format!("two-writers-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let mut kept = Checkpoints::open(&folder, 1 << 20, Blobs::default()).unwrap();
        let version = Version {
            lineage: w.header.lineage,
            zone: w.header.zone,
            epoch: w.header.epoch,
            sequence: w.tree.next(),
        };
        kept.take(&mut w.tree, version, 0, b"a fork").unwrap();
        kept.wait().unwrap();
        made.borrow_mut().clear();
        let bytes = std::fs::read(folder.join("ckpt-00000000000000000000")).unwrap();
        Base::read(w.header.stored(), &bytes).unwrap()
    });
    let mut common = 0;
    for t in 0..240u64 {
        if t == COMMON {
            common = made.borrow().len();
        }
        script::tick(&mut w, t * 20, if t < COMMON { 2 } else { movers }, 30 * 20);
    }
    let node = w.tree.node(w.tree.root()).unwrap();
    let (root, kind) = (node.id(), node.kind().clone());
    let parts = made.borrow().clone();
    Life {
        header: w.header.clone(),
        root,
        kind,
        base,
        parts,
        common,
        hash: state_hash(&mut w.tree).unwrap(),
    }
}

fn open<'a>(l: &Life, s: &'a Mirrored) -> Result<Archiver<&'a Mirrored>, Refusal> {
    let mut a = match &l.base {
        Some(base) => Archiver::open_based(s, "", base)?,
        None => Archiver::open(s, "", &l.header, l.root, l.kind.clone())?,
    };
    a.set_small();
    Ok(a)
}

trait Small {
    fn set_small(&mut self);
}
impl Small for Archiver<&Mirrored> {
    fn set_small(&mut self) {
        self.packer.set_target(8 << 10);
    }
}

/// Parts `from..` of `l`, until one closes an object when `one`: the next part's number.
fn feed(a: &mut Archiver<&Mirrored>, l: &Life, from: usize, one: bool) -> Result<usize, Refusal> {
    let before = a.writes().objects;
    for (n, p) in l.parts.iter().enumerate().skip(from) {
        a.push(n as u64, p.clone())?;
        if one && a.writes().objects > before {
            return Ok(n + 1);
        }
    }
    a.flush()?;
    Ok(l.parts.len())
}

fn said<T>(r: &Result<T, Refusal>) -> String {
    match r {
        Ok(_) => "no refusal".into(),
        Err(e) => format!("{}: {}", e.name, e.detail),
    }
}

/// What a rebuild from the store alone gives.
fn rebuilt(s: &Mirrored, old: &Life, new: &Life) -> String {
    let f = match fetch(&s, "") {
        Ok(f) => f,
        Err(e) => return format!("fetch refuses, {}: {}", e.name, e.detail),
    };
    let held: Vec<&Vec<u8>> = f.segments.iter().flat_map(|s| &s.records).collect();
    let of = |l: &Life| held.iter().zip(&l.parts).skip(l.common).filter(|(a, b)| **a == *b).count();
    let parts = format!("{} parts, past the common ones {} the old one's and {} the new one's", held.len(), of(old), of(new));
    let state = match restore(&f) {
        Ok(mut tree) => match state_hash(&mut tree).unwrap() {
            h if h == new.hash => "the new one's state".to_owned(),
            h if h == old.hash => "the old one's state".to_owned(),
            _ => "a state of neither".to_owned(),
        },
        Err(e) => format!("restore refuses, {}: {}", e.name, e.detail),
    };
    format!("{parts}; {state}")
}

#[test]
fn what_two_writers_of_one_archive_leave() {
    for fork in [false, true] {
        let (old, new) = (life("old", fork, 2), life("new", fork, 3));
        assert_eq!(old.common, new.common);
        assert_eq!(old.parts[..old.common], new.parts[..new.common]);
        assert_ne!(old.parts[old.common], new.parts[new.common]);
        for order in ["the old one closes an object after the new one opened", "the old one closes an object before the new one opens", "the new one closes first"] {
            let s = Mirrored(Memory::default());
            let mut a = open(&old, &s).unwrap();
            // The common parts are in it, whole objects and the start of the next.
            let mut at = 0;
            for (n, p) in old.parts[..old.common].iter().enumerate() {
                a.push(n as u64, p.clone()).unwrap();
                at = n + 1;
            }
            println!("== fork {fork}, {order}: {} parts in common, closed to {}", old.common, a.durable_cursor());
            if order.contains("before") {
                at = feed(&mut a, &old, at, true).unwrap();
            }
            let mut b = open(&new, &s).unwrap();
            println!("   the new one opens at {}", b.durable_cursor());
            for (n, p) in new.parts[..new.common].iter().enumerate() {
                b.push(n as u64, p.clone()).unwrap();
            }
            if order.contains("after") {
                feed(&mut a, &old, at, true).unwrap();
            }
            let told = feed(&mut b, &new, new.common, false);
            println!("   the new one is told: {}", said(&told));
            if order.contains("first") {
                println!("   the old one is told: {}", said(&feed(&mut a, &old, at, false)));
            }
            println!("   in the store: {}", rebuilt(&s, &old, &new));
            if told.is_err() {
                let again = open(&new, &s).and_then(|mut b| feed(&mut b, &new, 0, false));
                println!("   the new one, restarted, is told: {}", said(&again));
                println!("   in the store: {}", rebuilt(&s, &old, &new));
            }
        }
    }
}
