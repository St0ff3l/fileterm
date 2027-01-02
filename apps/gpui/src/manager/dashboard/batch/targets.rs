use super::super::Row;
use serde_json::{Value, json};
use std::collections::{BTreeSet, HashMap};

pub(in crate::manager::dashboard) const LIMIT: usize = 16;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Target {
    pub profile: String,
    tab: String,
    revision: String,
}
impl Target {
    pub(super) fn request(&self) -> Value {
        json!({"profileId":self.profile,"tabId":self.tab,"sessionRevision":self.revision})
    }
}

pub(super) fn eligible<'a>(
    tabs: impl IntoIterator<Item = &'a Value>,
    sessions: &Value,
) -> HashMap<String, Target> {
    let mut targets = HashMap::new();
    for tab in tabs {
        if tab["sessionType"] != "ssh" || (tab["isBackground"] == true && !tab["source"].is_null())
        {
            continue;
        }
        let (Some(id), Some(profile)) = (tab["id"].as_str(), tab["profileId"].as_str()) else {
            continue;
        };
        let session = &sessions[id];
        if profile.is_empty()
            || id.is_empty()
            || targets.contains_key(profile)
            || session["profileId"] != profile
            || session["connected"] != true
            || session["capabilities"]["shellIntegration"] != true
            || session["deviceMode"] == "network-device"
        {
            continue;
        }
        let Some(revision) = session["aiSessionRevision"]
            .as_str()
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        targets.insert(
            profile.to_owned(),
            Target {
                profile: profile.to_owned(),
                tab: id.to_owned(),
                revision: revision.to_owned(),
            },
        );
    }
    targets
}

#[derive(Clone)]
pub(super) struct Host {
    pub target: Target,
    pub name: String,
    pub address: String,
}

#[derive(Clone, Default)]
pub(in crate::manager::dashboard) struct Selection {
    pub(super) available: HashMap<String, Target>,
    pub(super) checked: BTreeSet<String>,
}

impl Selection {
    pub(in crate::manager::dashboard) fn sync<'a>(
        &mut self,
        rows: &[Row],
        tabs: impl IntoIterator<Item = &'a Value>,
        sessions: &Value,
        profiles: &[Value],
    ) {
        self.available = eligible(tabs, sessions);
        self.checked.retain(|id| {
            self.available.contains_key(id)
                && profiles.iter().any(|profile| {
                    profile["id"].as_str() == Some(id.as_str())
                        && profile["type"] == "ssh"
                        && profile["deviceMode"] != "network-device"
                })
        });
        self.available.retain(|id, _| {
            rows.iter().any(|r| {
                r.id == id
                    && r.node.text("type") == "ssh"
                    && r.node.text("deviceMode") != "network-device"
            })
        });
    }
    pub(super) fn toggle(&mut self, id: &str, selected: bool) {
        if !self.available.contains_key(id) {
            return;
        }
        self.checked.retain(|id| self.available.contains_key(id));
        if !selected {
            self.checked.remove(id);
        } else if self.checked.len() < LIMIT {
            self.checked.insert(id.to_owned());
        }
    }
    pub(super) fn visible_count(&self) -> usize {
        self.checked
            .iter()
            .filter(|id| self.available.contains_key(*id))
            .count()
    }
    pub(super) fn hosts(&self, rows: &[Row]) -> Vec<Host> {
        rows.iter()
            .filter(|r| self.checked.contains(r.id))
            .filter_map(|r| {
                Some(Host {
                    target: self.available.get(r.id)?.clone(),
                    name: r.columns[0].clone(),
                    address: r.columns[1].clone(),
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_first_matching_foreground_ssh_revision_is_eligible() {
        let tabs = (0..11)
            .map(|i| {
                json!({
                    "id":i.to_string(),"profileId":"a","sessionType":if i==0{"local"}else{"ssh"},
                    "isBackground":i==1, "source":"hidden"
                })
            })
            .collect::<Vec<_>>();
        let mut sessions = json!({});
        for i in 0..11 {
            sessions[i.to_string()] = json!({"profileId":"a","connected":true,"capabilities":{"shellIntegration":true},"aiSessionRevision":"r"});
        }
        sessions["2"]["profileId"] = json!("wrong");
        sessions["3"]["connected"] = json!(false);
        sessions["4"]["capabilities"] = Value::Null;
        sessions["5"]["deviceMode"] = json!("network-device");
        sessions["6"]["aiSessionRevision"] = json!("");
        sessions["7"]["aiSessionRevision"] = Value::Null;
        let targets = eligible(&tabs, &sessions);
        assert_eq!(targets.len(), 1);
        assert_eq!(
            targets["a"].request(),
            json!({"profileId":"a","tabId":"8","sessionRevision":"r"})
        );
        sessions["8"]["aiSessionRevision"] = json!("changed");
        assert_ne!(targets["a"], eligible(&tabs, &sessions)["a"]);
        assert!(eligible(&tabs, &Value::Null).is_empty());
    }
    #[test]
    fn selection_limit_is_enforced_on_the_action() {
        let mut s = Selection::default();
        for i in 0..=LIMIT {
            let id = i.to_string();
            s.available.insert(
                id.clone(),
                Target {
                    profile: id.clone(),
                    tab: id.clone(),
                    revision: "v".into(),
                },
            );
            s.toggle(&id, true);
        }
        assert_eq!(s.checked.len(), 16);
        assert!(!s.checked.contains("16"));
        s.toggle("0", false);
        s.toggle("missing", true);
        s.toggle("16", true);
        assert!(s.checked.contains("16"));
        s.available.remove("16");
        assert!(s.checked.contains("16"));
        assert_eq!(s.visible_count(), 15);
        s.toggle("0", true);
        assert!(!s.checked.contains("16"));
        assert_eq!(s.visible_count(), 16);
        s.sync(&[], &[], &Value::Null, &[]);
        assert!(s.checked.is_empty());
    }
}
