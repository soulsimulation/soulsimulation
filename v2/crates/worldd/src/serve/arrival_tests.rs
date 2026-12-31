use super::*;

const FACTS: &str = r#"{"places": [
        {"id": "e_1.area", "name": "place-region-campus-quad",
         "polygon": [[-29000, -109000], [5000, -109000], [5000, -85000], [-29000, -85000]]},
        {"id": "e_2.footpath", "name": "a-path", "line": [[0, 0], [10000, 4000]]},
        {"id": "e_3.area", "name": "bare"}
    ]}"#;

/// A world names its arrival place by name or id; Souls arrive at the middle of its outline (Eden's campus quad:
/// its fountain), or of its line; a place the facts lack, or one with no outline, is refused by name; a world that
/// names none keeps its entry.
#[test]
fn an_arrival_place_is_the_middle_of_its_outline() {
    let facts = json::parse(FACTS).unwrap();
    assert_eq!(
        arrival_of(&facts, "place-region-campus-quad"),
        Ok((-12_000, -97_000))
    );
    assert_eq!(arrival_of(&facts, "e_1.area"), Ok((-12_000, -97_000)));
    assert_eq!(arrival_of(&facts, "a-path"), Ok((5_000, 2_000)));
    assert!(
        arrival_of(&facts, "nowhere")
            .unwrap_err()
            .starts_with("arrival-unknown")
    );
    assert!(
        arrival_of(&facts, "bare")
            .unwrap_err()
            .starts_with("arrival-unknown")
    );
    let named = json::parse(r#"{"arrival": "a-path"}"#).unwrap();
    assert_eq!(arrival(&named, FACTS), Ok(Some((5_000, 2_000))));
    let none = json::parse(r#"{"entry": [1, 2]}"#).unwrap();
    assert_eq!(arrival(&none, FACTS), Ok(None));
}
