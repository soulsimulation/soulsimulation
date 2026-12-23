# gen.py <checkout>: v2/tools/ops/tests/trial_words.rs from the helpers that checkout's own tests have.
import re,sys
v2=sys.argv[1]+'/v2/'
a=open(v2+'tools/ops/tests/world_restore.rs').read()
s=open(v2+'crates/worldd/tests/serve.rs').read()
head=a[:a.index("/// What the bucket holds of the world:")]
head=re.sub(r'^//!.*\n','',head,flags=re.M)
def fn(name):
    m=re.search(r'^fn '+name+r'\(.*?^}\n',s,re.M|re.S); assert m,name; return m.group(0)
walk=re.search(r'^fn walk\(.*?^}\n',a,re.M|re.S).group(0)
say=walk.replace('fn walk(','fn say(').replace('z_m: i64) -> u64','z_m: i64, words: &str) -> u64')
param='''        parameters: BTreeMap::from([(
            1,
            Value::Array(vec![i(x_m * 1_000_000), i(0), i(z_m * 1_000_000)]),
        )]),'''
assert say.count(param)==1 and 'words: &str' in say
say=say.replace(param,'''        parameters: BTreeMap::from([
            (1, Value::Array(vec![i(x_m * 1_000_000), i(0), i(z_m * 1_000_000)])),
            (2, Value::Map(BTreeMap::from([(worldd::words::WORDS, Value::Bytes(words.as_bytes().to_vec()))]))),
        ]),''')
mine=r'''
fn drill() -> PathBuf { PathBuf::from(std::env::var("DRILL").expect("DRILL")) }

/// The Soul, the world's root and its ground, from the world's own folder.
fn ids(dir: &Path) -> (Id, Id, Id) {
    let im = import_eden::load(&std::fs::read_to_string(dir.join("facts.json")).unwrap()).expect("loads");
    let meta = json::parse(&std::fs::read_to_string(dir.join("world.json")).unwrap()).unwrap();
    let scope: [u8; 16] = from_hex(meta.get("souls_scope").and_then(json::Value::str).unwrap()).unwrap().try_into().unwrap();
    (Id::new(Scope(scope), 1).unwrap(), im.nodes["world"], im.nodes["ground"])
}

fn words_of(dir: &Path) -> sim::text::Store {
    let (_, root, _) = ids(dir);
    sim::text::Store::open_dir(&dir.join("log.text"), Minter::new(worldd::words::scope(root.scope()))).expect("the words open")
}

/// Each reference the world's log names, in the order they were given, and what it reads as.
fn told(dir: &Path) -> Vec<(Id, String)> {
    let (soul, _, _) = ids(dir);
    let mut refs = references_in(&dir.join("log"));
    refs.sort_by_key(|r| r.counter());
    let body = born_body(&dir.join("log"), soul);
    let t = words_of(dir);
    let out = refs.into_iter().map(|r| (r, match t.read(r, &[body]) {
        Ok(b) => String::from_utf8(b).unwrap(),
        Err(e) => format!("({})", e.name),
    })).collect();
    t.close();
    out
}

fn erase(dir: &Path, words: &str, grades: &[Grade]) {
    let (soul, _, _) = ids(dir);
    let r = told(dir).into_iter().find(|(_, w)| w == words).expect("said").0;
    let t = words_of(dir);
    for g in grades { t.remove(r, born_body(&dir.join("log"), soul), 0, *g).expect("removed"); }
    t.close();
}

#[test]
#[ignore]
fn make() {
    let (_, worldd) = programs();
    let d = drill();
    std::fs::create_dir_all(&d).unwrap();
    let (seed, _, _, _) = seeded(&worldd, &d);
    let world = d.join("world");
    std::fs::rename(&seed, &world).unwrap();
    let (body, root, ground) = ids(&world);
    std::fs::write(d.join("instance"), format!("{0}-{0}-{1}", to_hex(&root.scope().0), root.counter())).unwrap();
    std::fs::write(d.join("recovery.key"), "a test passphrase, never production's\n").unwrap();
    let spec = format!("folder:{}", d.join("store").display());
    let backup = [
        ("SOULS_BACKUP_URL", format!("folder:{}", d.join("backup").display())),
        ("SOULS_BACKUP_KEY_FILE", d.join("recovery.key").display().to_string()),
        ("SOULS_BACKUP_SHIP_S", "1".to_owned()),
    ];
    let args = ["--store", spec.as_str(), "--machine", "machine-a"];
    let socket = std::env::temp_dir().join("tw.sock");
    let mut seq = 0;
    let mut speak = |s: &mut UnixStream, words: &str| {
        seq += 1;
        assert_eq!(say(s, body, ground, seq, if seq % 2 == 0 { -38 } else { -34 }, 30, words), 1, "{words}: a receipt");
    };
    let mut w = Served::start(&worldd, &world, &socket, &args, &backup);
    w.line("listening");
    let mut s = connect(&socket);
    for l in ["1 the bread is warm", "2 taken back, before the copy", "3 the well is deep", "4 taken back, after the copy", "5 the lamp is lit"] {
        speak(&mut s, l);
    }
    std::thread::sleep(Duration::from_secs(5));
    w.kill();
    erase(&world, "2 taken back, before the copy", &[Grade::Erased]);
    let mut w = Served::start(&worldd, &world, &socket, &args, &backup);
    w.line("listening");
    std::thread::sleep(Duration::from_secs(12));
    w.kill();
    // From here on nothing is copied: what follows is newer than the backup.
    erase(&world, "4 taken back, after the copy", &[Grade::Hidden, Grade::Erased]);
    let mut w = Served::start(&worldd, &world, &socket, &args, &[]);
    w.line("listening");
    let mut s = connect(&socket);
    for l in ["6 rain is coming", "7 the gate is open", "8 good night"] {
        speak(&mut s, l);
    }
    std::thread::sleep(Duration::from_secs(5));
    w.kill();
    for (r, w) in told(&world) { println!("said {} {w}", r.counter()); }
}

#[test]
#[ignore]
fn read() {
    for (r, w) in told(&drill()) { println!("reads {} {w}", r.counter()); }
}

#[test]
#[ignore]
fn speak() {
    let d = drill();
    let (body, _, ground) = ids(&d);
    let mut s = connect(Path::new(&std::env::var("DRILL_SOCKET").unwrap()));
    let n = say(&mut s, body, ground, 101, -30, 30, &std::env::var("DRILL_WORDS").unwrap());
    println!("answer {n}");
}

/// Damages the backup's sealed copy at one record of HURT (`text` or `removed`), in every object that holds the file.
#[test]
#[ignore]
fn hurt() {
    use directoryd::backup::{Key, unpack};
    let pack = |files: &Vec<(String, Vec<u8>)>| {
        let mut out = Vec::new();
        for (p, b) in files {
            out.extend_from_slice(&(p.len() as u32).to_be_bytes());
            out.extend_from_slice(p.as_bytes());
            out.extend_from_slice(&(b.len() as u64).to_be_bytes());
            out.extend_from_slice(b);
        }
        out
    };
    let (root, file) = (PathBuf::from(std::env::var("DRILL").unwrap()), std::env::var("HURT").unwrap());
    let key = Key::from_env().expect("a key file").expect("a key");
    let mut done = 0;
    for name in ["text", "removals"] {
        for e in std::fs::read_dir(root.join("store/worlds")).unwrap() {
            let world = e.unwrap().file_name().into_string().unwrap();
            let k = format!("store/worlds/{world}/{name}");
            let Ok(sealed) = std::fs::read(root.join(&k)) else { continue };
            let mut files = unpack(&key.open(&k, &sealed).expect("opens")).expect("unpacks");
            for (p, b) in &mut files {
                let is = if p.is_empty() { "removed" } else { p.rsplit('/').next().unwrap() };
                if is != file { println!("hurt: {k}: {p:?} {} bytes, left", b.len()); continue; }
                // The third sentence of `text`, the first entry of the list: two bytes of its body.
                let mut at = 0;
                let skip = if file == "text" { 2 } else { 0 };
                for _ in 0..skip {
                    at += 8 + u32::from_le_bytes(b[at..at + 4].try_into().unwrap()) as usize;
                }
                let n = u32::from_le_bytes(b[at..at + 4].try_into().unwrap()) as usize;
                b[at + 8 + n - 1] ^= 0x20;
                b[at + 8 + n - 3] ^= 0x10;
                println!("hurt: {k}: {p:?} {} bytes, the record at byte {at}", b.len());
                done += 1;
            }
            std::fs::write(root.join(&k), key.seal(&k, &pack(&files)).expect("seals")).unwrap();
        }
    }
    assert!(done > 0, "a copy was damaged");
}
'''
out='#![allow(clippy::all, dead_code, unused_imports)]\n'+head+say+fn('references_in')+fn('born_body')+mine
out=out.replace('use directoryd::directory::Directory;','use replica::audience::references;\nuse replica::effects::{Body, Change};\nuse replica::ids::Minter;\nuse sim::log::{FileStore, Log};\nuse sim::text::Grade;\nuse directoryd::directory::Directory;',1)
open(v2+'tools/ops/tests/trial_words.rs','w').write(out)
