use crate::commands::{
    app_compare_and_set_ui_state_item, app_get_ui_state_item, app_set_ui_state_item,
};
use crate::runtime::{AppHandle, StandaloneRuntime};
use std::sync::{Arc, Barrier};

#[test]
fn concurrent_same_key_writes_do_not_overwrite_each_other() {
    let dir = std::env::temp_dir().join(format!("fileterm-ui-state-cas-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let app = AppHandle::from_web(StandaloneRuntime::new(
        dir.clone(),
        dir.clone(),
        dir.clone(),
    ));
    let key = "ssh-key-manager-ui".to_owned();
    assert!(
        app_compare_and_set_ui_state_item(app.clone(), key.clone(), None, "initial".into())
            .unwrap()
    );
    app_set_ui_state_item(app.clone(), "other".into(), "keep".into()).unwrap();
    let barrier = Arc::new(Barrier::new(2));
    let workers = ["first", "second"].map(|value| {
        let (app, key, barrier) = (app.clone(), key.clone(), barrier.clone());
        std::thread::spawn(move || {
            barrier.wait();
            app_compare_and_set_ui_state_item(app, key, Some("initial".into()), value.into())
                .unwrap()
        })
    });
    assert_eq!(
        workers
            .into_iter()
            .map(|worker| worker.join().unwrap())
            .filter(|saved| *saved)
            .count(),
        1
    );
    assert!(["first", "second"].contains(
        &app_get_ui_state_item(app.clone(), key)
            .unwrap()
            .unwrap()
            .as_str()
    ));
    assert_eq!(
        app_get_ui_state_item(app.clone(), "other".into())
            .unwrap()
            .as_deref(),
        Some("keep")
    );
    drop(app);
    std::fs::remove_dir_all(dir).unwrap();
}
