//! An imperative value chain: a request with no owner, whose mechanism is
//! `returns V when C; otherwise D`.

#[test]
fn an_ownerless_value_chain_is_a_request() {
    let prompt = "add a function named pick(value: usize) -> &'static str that returns `\"dev\"` when `value % 2 == 0`; otherwise `\"heldout\"` to src/filter.rs";
    let (made, _, _) = rheo_rust::request_loop(prompt).expect("request");
    let flat: String = made.body.split_whitespace().collect();
    assert_eq!(flat, "ifvalue%2==0{\"dev\"}else{\"heldout\"}");
}
