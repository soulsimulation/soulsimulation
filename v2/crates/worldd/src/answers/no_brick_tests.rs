//! #3765 A4: the writer of an answered row against the log's reader, over many intent words.
use super::*;

/// Text the encoding allows (rule 6), so each word could arrive in an intent.
const ALPHABET: &[u8] = b"abcdefgxyzABCZ0189_-.:/@";

/// A tick record holding one answered row whose intent carries `word` as its verb and as a form argument.
fn record(row_intent: Value) -> Vec<u8> {
    let row = Value::Map(BTreeMap::from([
        (1, Value::Bytes(vec![1])),
        (2, Value::Uint(1)),
        (4, Value::Bytes(vec![2])),
        (5, row_intent),
    ]));
    encode(&Value::Map(BTreeMap::from([
        (1, Value::Bytes(Hash::of(Purpose::Header, b"h").to_bytes())),
        (2, Value::Array(Vec::new())),
        (ANSWERED, Value::Array(vec![row])),
    ])))
    .unwrap()
}

#[test]
fn every_logged_intent_word_reads_back() {
    let mut seed: u64 = 0x3765;
    let mut next = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    let (mut names, mut not_names) = (0, 0);
    for _ in 0..20_000 {
        // Half the words are near-names: lowercase parts round one colon, as a client means them.
        let near = next() % 2 == 0;
        let alphabet: &[u8] = if near { b"abcxyz019_-" } else { ALPHABET };
        let len = 1 + (next() % 24) as usize;
        let mut word: String = (0..len)
            .map(|_| alphabet[(next() % alphabet.len() as u64) as usize] as char)
            .collect();
        if near {
            word.insert(0, 'a');
            word.insert(1 + (next() % len as u64) as usize, ':');
        }
        let text = Value::Text(Name::new(&word).expect("the alphabet is names' bytes"));
        let intent = Value::Map(BTreeMap::from([
            (2, text.clone()),
            (
                4,
                Value::Map(BTreeMap::from([(
                    1,
                    Value::Array(vec![Value::Array(vec![
                        Value::Bytes(b"thing".to_vec()),
                        text,
                    ])]),
                )])),
            ),
        ]));
        // Intake's check and the reader agree: what intake passes, the reader reads as written.
        let raw = Part::read(&record(intent.clone()));
        let refused = replica::effects::not_a_name(&intent).is_some();
        assert_eq!(raw.is_err(), refused, "intake and reader agree on {word:?}");
        if refused {
            not_names += 1
        } else {
            names += 1
        }
        // The writer never logs what the reader refuses, and keeps a name as it is.
        let logged = logged_intent(intent.clone());
        Part::read(&record(logged.clone()))
            .unwrap_or_else(|r| panic!("{word:?} logged unreadable: {r}"));
        if !refused {
            assert_eq!(logged, intent, "a name is logged as written");
        }
    }
    assert!(
        names > 100 && not_names > 100,
        "both kinds tried: {names} names, {not_names} not"
    );
}
