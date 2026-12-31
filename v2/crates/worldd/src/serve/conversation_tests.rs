use super::*;

#[test]
fn served_body_can_claim_each_conversation_role() {
    let kind = conversation().unwrap();
    let body = replica::bodies::Body::new(humanoid().unwrap());
    for role in &kind.roles {
        let held = body.plan(1, &kind.shape(role)).unwrap();
        assert_eq!(held.holds, vec![Name::new("souls:voice").unwrap()]);
    }
}
