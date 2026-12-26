//! Prints what the window would receive, for checking the screen without the app.

use studio::player::Silent;
use studio::Session;

#[test]
fn view_has_what_the_window_reads() {
    let dir = std::env::temp_dir().join(format!("trancemakr-view-{}", std::process::id()));
    let session = Session::open(dir, Box::new(Silent::default())).unwrap();
    let v = session.view("Lead");
    for key in [
        "project", "revision", "playing", "has_loop", "sounds", "selected", "steps", "can_undo",
    ] {
        assert!(!v[key].is_null(), "{key} missing");
    }
    assert_eq!(v["selected"], "Lead");
    assert!(session.picture("Lead").unwrap().starts_with(b"\x89PNG"));
    if let Ok(out) = std::env::var("TRANCEMAKR_VIEW_OUT") {
        std::fs::write(format!("{out}/view.json"), v.to_string()).unwrap();
        std::fs::write(
            format!("{out}/picture.png"),
            session.picture("Lead").unwrap(),
        )
        .unwrap();
    }
}
