use super::*;

#[test]
fn update_311_launch_proof_is_bound_to_nonce_build_path_and_version() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("Updates");
    let stage = Stage::new(&root).unwrap();
    let app = tmp.path().join("ReaderTrial.app");
    let file = stage.dir.join("relaunch.toml");
    let tried = stage.dir.join("relaunch-tried.toml");
    restart::save(&file, vec![]).unwrap();
    let nonce = "4bff208d-0955-409d-aa61-086910b5d721";
    let marker = stage.dir.join(format!("launch-ok-{nonce}"));
    let mut launch = serde_json::json!({"nonce":nonce,"version":"0.0.0","build":BUILD,"folder":stage.dir.file_name().unwrap().to_str(),"restart":true,"path":app,"fallback":{"version":VERSION,"build":BUILD}});
    let mut u = Updates::default();
    u.load(root.clone());
    let write = |body: &serde_json::Value| {
        atomic::write(&root.join("launch.json"), body.to_string().as_bytes()).unwrap()
    };
    write(&launch);
    u.confirm(&app);
    assert!(!marker.exists());
    assert_eq!(u.restore.take(), Some(tried.clone()));
    restart::save(&file, vec![]).unwrap();
    launch["version"] = VERSION.into();
    launch["build"] = "99.99".into();
    write(&launch);
    u.confirm(&app);
    assert!(!marker.exists());
    assert_eq!(u.restore.take(), Some(tried.clone()));
    restart::save(&file, vec![]).unwrap();
    launch["build"] = BUILD.into();
    write(&launch);
    u.confirm(tmp.path());
    assert!(!marker.exists());
    assert!(file.exists());
    u.confirm(&app);
    assert_eq!(u.restore, Some(tried));
    assert!(!file.exists());
    let proof: serde_json::Value =
        serde_json::from_slice(&paths::read_regular(&marker, 1024).unwrap()).unwrap();
    assert_eq!(proof["nonce"], nonce);
    assert_eq!(proof["pid"], std::process::id());
    assert_eq!(proof["version"], VERSION);
    assert_eq!(proof["build"], BUILD);
}

#[test]
fn update_311_offline_and_background_states_have_no_reader_row() {
    let mut u = Updates::default();
    for state in [
        State::Idle,
        State::Current,
        State::Checking,
        State::Downloading("0.14.24".into()),
        State::Offline,
        State::Download,
    ] {
        u.state = state;
        assert!(u.menu().1.is_none());
    }
    assert_eq!(u.menu().0, "Download Update…");
    u.state = State::Offline;
    assert_eq!(u.menu().0, "Check for Updates…");
    u.state = State::Failed;
    assert_eq!(u.menu().1.unwrap().0, "Update Failed");
    u.silent = true;
    assert!(u.menu().1.is_none());
}

#[test]
fn update_319_a_clicked_check_that_finds_no_internet_shows_the_failed_mark() {
    let mut u = Updates {
        enabled: true,
        ..Updates::default()
    };
    for state in [State::Failed, State::Offline] {
        u.state = state;
        let (look, tip) = u.start_button().unwrap();
        assert!(matches!(look, Look::Failed));
        assert_eq!(tip, "Couldn't check. Click to try again");
    }
    u.silent = true;
    assert!(matches!(u.start_button().unwrap().0, Look::Idle));
}

#[test]
fn windows_that_end_cove_are_opened_only_once() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("Updates");
    let stage = Stage::new(&root).unwrap();
    let app = tmp.path().join("ReaderTrial.app");
    let [waiting, tried] =
        ["relaunch.toml", "relaunch-tried.toml"].map(|name| stage.dir.join(name));
    let record = serde_json::json!({"nonce":"4bff208d-0955-409d-aa61-086910b5d721",
        "version":VERSION,"build":BUILD,"folder":stage.dir.file_name().unwrap().to_str(),
        "restart":true,"path":app,"fallback":{"version":"0.0.0","build":"0.0"}});
    atomic::write(&root.join("launch.json"), record.to_string().as_bytes()).unwrap();
    let started = || {
        let mut u = Updates::default();
        u.load(root.clone());
        u.confirm(&app);
        u.restore
    };
    restart::save(&waiting, vec![]).unwrap();
    assert_eq!(started(), Some(tried.clone()));
    // Cove ended before they were open. It starts without them.
    assert_eq!(started(), None);
    assert!(!tried.exists());

    // The version before gets a try of its own after the new one failed.
    restart::save(&waiting, vec![]).unwrap();
    assert_eq!(started(), Some(tried.clone()));
    restart::save(&waiting, vec![]).unwrap();
    assert_eq!(started(), Some(tried));
    assert_eq!(started(), None);
}
