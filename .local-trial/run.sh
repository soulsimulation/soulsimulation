# #9515, switch back both ways: one inbox folder, opened by the new gateway, then by 0.197's, then by the new one.
set -uo pipefail
bad=0
OLD=5273d9e3dad3f52667ef3ba0e2769a3de75eda2a
root=$PWD
export SWITCH_DIR=$RUNNER_TEMP/switch-inbox CARGO_TARGET_DIR=$root/v2/target
git fetch -q --depth 1 origin $OLD && git worktree add -q "$RUNNER_TEMP/old" $OLD || exit 1
git -C "$RUNNER_TEMP/old" rev-parse HEAD
cat > common.rs <<'R'
    use super::*;
    use crate::inbox::{Item, Kind};
    use replica::ids::{Id, Scope};
    fn item(n: u64, at: i64) -> Item {
        Item {
            id: format!("i_{n}"),
            kind: Kind::Whisper,
            speaker: Id::new(Scope([3; 16]), 1).unwrap(),
            words: Some(format!("line {n}")),
            said_at: at,
            invitation: None,
        }
    }
    fn dir() -> PathBuf {
        std::env::var("SWITCH_DIR").unwrap().into()
    }
    fn now() -> i64 {
        i64::try_from(crate::unix_ms()).unwrap()
    }
    // The whole runtime opens the folder, as the gateway does at its start.
    fn opens() {
        let threads = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let _on = threads.enter();
        let r = crate::inbox::Runtime::open(dir(), dir().join("profiles")).expect("the runtime opens");
        drop(r);
        std::thread::sleep(std::time::Duration::from_millis(300));
    }
    #[allow(dead_code)]
    fn words(s: &mut Store, grant: &str) -> Vec<String> {
        let f = s.frame(grant, now()).unwrap();
        let items = f.get("inbox").unwrap().get("items").unwrap().arr().unwrap().to_vec();
        items.iter().map(|i| i.get("words").unwrap().str().unwrap().to_owned()).collect()
    }
R
{ echo '#[cfg(test)]'; echo 'mod switch_9515 {'; cat common.rs; cat <<'R'
    fn world() -> [u8; 32] {
        sha256(b"world")
    }
    #[test]
    fn first_the_new_one_writes() {
        let _ = fs::remove_dir_all(dir());
        let (mut s, at) = (Store::open(dir()).unwrap(), now());
        for g in ["a", "b", "c"] {
            s.register(g, [1; 32], at).unwrap();
            s.put(g, item(1, at), at).unwrap();
            s.put(g, item(2, at), at).unwrap();
            s.reached(g, &world(), u64::try_from(at / 1000).unwrap());
            s.heard(g, at).unwrap();
        }
        s.reached_now().write(&BTreeSet::new()).unwrap();
        fs::write(dir().join("noted"), (at / 1000).to_string()).unwrap();
        fs::write(dir().join("said-1-2"), at.to_string()).unwrap();
        drop(s);
        opens();
        println!("NEW wrote: {:?}", fs::read_dir(dir()).unwrap().map(|f| f.unwrap().file_name()).collect::<Vec<_>>());
    }
    #[test]
    fn third_the_new_one_reads_what_0197_left() {
        opens();
        let mut s = Store::open(dir()).unwrap();
        let noted: u64 = fs::read_to_string(dir().join("noted")).unwrap().parse().unwrap();
        assert!(!s.reached_unread());
        assert_eq!(words(&mut s, "a"), ["line 2", "line 3"], "its words, and what 0.197 kept");
        // The noted second is the old one: the world is asked for all since, never told that nothing is missing.
        assert_eq!(s.resume("a", &world(), now()), Some((noted, true)));
        let f = s.frame("a", now()).unwrap();
        let c = f.get("inbox").unwrap().get("coverage").unwrap();
        assert_eq!(c.get("complete"), Some(&Json::Bool(false)), "not before the world answered");
        // The world sends them again, each with the time in its log, when it was said: each is there once, and the one
        // that was read does not return.
        let said = |f: &str| fs::read_to_string(dir().join(f)).unwrap().parse::<i64>().unwrap();
        let (first, third, fourth) = (said("said-1-2"), said("said-3"), now());
        assert!(first < third && third < fourth, "{first} {third} {fourth}");
        for _ in 0..2 {
            for (n, at) in [(1, first), (2, first), (3, third), (4, fourth)] {
                s.put("a", item(n, at), now()).unwrap();
            }
            assert_eq!(words(&mut s, "a"), ["line 2", "line 3", "line 4"]);
        }
        // A word said later under an id 0.197 noted is another word: kept, once.
        for _ in 0..2 {
            s.put("a", item(3, fourth + 1), now()).unwrap();
            assert_eq!(words(&mut s, "a"), ["line 2", "line 3", "line 4", "line 3"]);
        }
        // Removed under 0.197, and begun again: no record, and nothing of the removed ones stays in the file.
        assert_eq!(s.resume("b", &world(), now()), None);
        assert_eq!(s.resume("c", &world(), now()), None);
        let raw = fs::read_to_string(dir().join("heard")).unwrap();
        assert_eq!(raw.matches("\"grant\"").count(), 1, "{raw}");
        // Back after more than a day of 0.197: a gap.
        assert!(!s.resume("a", &world(), now() + TTL + 5_000).unwrap().1);
        println!("NEW read what 0.197 left");
    }
}
R
} >> v2/crates/gatewayd/src/inbox_store.rs
{ echo '#[cfg(test)]'; echo 'mod switch_9515 {'; cat common.rs; cat <<'R'
    #[test]
    fn second_0197_opens_the_new_ones_folder() {
        assert!(dir().join("heard").is_file(), "the new file is there");
        let before = fs::read(dir().join("heard")).unwrap();
        opens();
        let mut s = Store::open(dir()).unwrap();
        for g in ["a", "b", "c"] {
            assert_eq!(words(&mut s, g), ["line 1", "line 2"]);
        }
        let at = now();
        fs::write(dir().join("said-3"), at.to_string()).unwrap();
        s.put("a", item(3, at), at).unwrap();
        s.ack("a", &["i_1".into()], None).unwrap();
        s.remove("b").unwrap();
        s.remove("c").unwrap();
        s.register("c", [1; 32], now()).unwrap();
        assert_eq!(words(&mut s, "a"), ["line 2", "line 3"]);
        assert_eq!(fs::read(dir().join("heard")).unwrap(), before, "it leaves the file alone");
        println!("0.197 read and wrote beside it");
    }
}
R
} >> "$RUNNER_TEMP/old/v2/crates/gatewayd/src/inbox_store.rs"
q='^\s*(Compiling|Checking|Downloaded|Downloading|Fresh) '
one() { ( cd "$1/v2" && cargo test -p gatewayd --locked --lib "$2" -- --nocapture 2>&1 | grep -vE "$q" | cut -c1-600 | tail -60; c=${PIPESTATUS[0]}; echo "$2 exit $c"; exit $c ); }
one "$root" first_the_new_one_writes || bad=1
one "$RUNNER_TEMP/old" second_0197_opens_the_new_ones_folder || bad=1
one "$root" third_the_new_one_reads_what_0197_left || bad=1
echo "switch exit $bad"
exit $bad
