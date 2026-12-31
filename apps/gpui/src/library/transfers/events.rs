use super::{reconcile_transfers, retain_history, scoped};
use crate::library::merge_transfer;
use serde_json::{Value, json};

#[test]
fn hydration_replays_pending_events_once_in_arrival_order() {
    let mut pending = Value::Null;
    for (id, at) in [("b", 5), ("a", 3), ("c", 7), ("b", 6), ("d", 8)] {
        merge_transfer(&mut pending, json!({"id":id,"updatedAt":at})).unwrap();
    }
    let mut initially_empty = Vec::new();
    reconcile_transfers(&pending, &mut initially_empty);
    assert_eq!(json!(initially_empty), pending["transfers"]);
    let mut snapshot = vec![
        json!({"id":"c","updatedAt":4}),
        json!({"id":"a","updatedAt":9}),
    ];
    reconcile_transfers(&pending, &mut snapshot);
    assert_eq!(
        snapshot,
        vec![
            json!({"id":"c","updatedAt":7}),
            json!({"id":"a","updatedAt":9}),
            json!({"id":"b","updatedAt":6}),
            json!({"id":"d","updatedAt":8}),
        ]
    );
    let hydrated = json!({"workspaceRevision":1,"transfers":snapshot});
    let mut cleared = Vec::new();
    reconcile_transfers(&hydrated, &mut cleared);
    assert!(cleared.is_empty());
}

#[test]
fn history_uses_creation_fallback_and_breaks_ties_by_index() {
    let mut items: Vec<_> = (0..202)
        .map(|i| json!({"id":i,"status":"done","createdAt":10}))
        .collect();
    items[0]["updatedAt"] = 11.into();
    items[201]["updatedAt"] = 0.into();
    retain_history(&mut items);
    assert_eq!(items.len(), 200);
    assert_eq!(items[0]["id"], 0);
    assert_eq!(items[1]["id"], 2);
    assert_eq!(items[199]["id"], 200);
}

#[test]
fn recoverable_and_unfinished_records_can_exceed_the_history_budget() {
    let mut required: Vec<_> = (0..201)
        .map(|i| json!({"id":i,"status":"interrupted"}))
        .collect();
    required.push(json!({"status":"failed","resumable":true}));
    required.push(json!({"status":"canceled","cleanupPending":true}));
    let mut items = required.clone();
    items.push(json!({"status":"done","updatedAt":50}));
    retain_history(&mut items);
    assert_eq!(items, required);
}

#[test]
fn only_visible_remote_roots_can_claim_a_sibling_transfer() {
    let tabs = [
        json!({"id":"root","profileId":"p","paneRoot":{
            "kind":"split","direction":"row","weights":[0.5,0.5],"children":[
                {"kind":"leaf","tabId":"root"},
                {"kind":"split","direction":"column","weights":[0.5,0.5],"children":[
                    {"kind":"leaf","tabId":"legacy"},{"kind":"leaf","tabId":"child"}
                ]}
            ]
        }}),
        json!({"id":"legacy","profileId":"p"}),
        json!({"id":"child","profileId":"p","paneRootTabId":"root"}),
        json!({"id":"local","profileId":"p","sessionType":"local"}),
        json!({"id":"hidden","profileId":"p","isBackground":true}),
        json!({"id":"live","profileId":"p","sessionType":"ssh"}),
        json!({"id":"","profileId":"p"}),
    ];
    let tasks = ["legacy", "child", "local", "hidden", "", "live"]
        .map(|id| json!({"profileId":"p","tabId":id}));
    assert_eq!(
        scoped(&tasks, &tabs, "root", "p"),
        tasks[..5].iter().collect::<Vec<_>>()
    );
    for id in ["legacy", "child", "local", "hidden", ""] {
        assert!(scoped(&tasks, &tabs, id, "p").is_empty());
    }
}
