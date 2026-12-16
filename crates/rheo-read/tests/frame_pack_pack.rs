use rheo_read::frame_pack::FramePack;

#[test]
fn declared_frame_pack_keeps_aliases_exact() {
    let pack = FramePack::declared();
    assert!(pack.value_has_attribute("brown", "color"));
    assert_eq!(pack.canonical("hepatic"), "liver");
    assert!(!pack.value_has_attribute("chartreuse", "color"));
}
