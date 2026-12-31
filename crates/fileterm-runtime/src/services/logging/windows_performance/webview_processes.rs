//! Cache browser identities at window creation; native sampling never waits on the UI.
use super::processes::creation_time;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

#[derive(Clone)]
enum Registration {
    Pending,
    Ready {
        pid: u32,
        created: u64,
    },
    Failed {
        stage: &'static str,
        error: i64,
        pid: Option<u32>,
    },
}
static WINDOWS: Mutex<BTreeMap<String, Arc<Mutex<Registration>>>> = Mutex::new(BTreeMap::new());

fn forget(label: &str, closing: &Arc<Mutex<Registration>>) {
    if let Ok(mut windows) = WINDOWS.lock() {
        if windows
            .get(label)
            .is_some_and(|current| Arc::ptr_eq(current, closing))
        {
            windows.remove(label);
        }
    }
}

#[derive(Clone)]
pub struct BrowserRegistration {
    label: String,
    state: Arc<Mutex<Registration>>,
}
impl BrowserRegistration {
    pub fn register(label: String) -> Option<Self> {
        let state = Arc::new(Mutex::new(Registration::Pending));
        WINDOWS.lock().ok()?.insert(label.clone(), state.clone());
        Some(Self { label, state })
    }
    pub fn closed(&self) {
        forget(&self.label, &self.state)
    }
    pub fn captured(&self, identity: Result<u32, i32>) {
        let registration = match identity {
            Ok(pid) => match creation_time(pid) {
                Ok(created) => Registration::Ready { pid, created },
                Err(error) => Registration::Failed {
                    stage: "browser-identity",
                    pid: Some(pid),
                    error: error.into(),
                },
            },
            Err(error) => Registration::Failed {
                stage: "browser-pid",
                pid: None,
                error: error.into(),
            },
        };
        if let Ok(mut state) = self.state.lock() {
            *state = registration;
        }
    }
    pub fn dispatch_failed(&self) {
        if let Ok(mut state) = self.state.lock() {
            *state = Registration::Failed {
                stage: "webview-dispatch",
                pid: None,
                error: -1,
            };
        }
    }
}

/// A PID alone can be recycled after a browser exits; validate its creation time each minute.
pub(super) fn snapshot() -> (Vec<u32>, Value) {
    let Ok(windows) = WINDOWS.try_lock() else {
        return (Vec::new(), json!({"status": "registry-busy"}));
    };
    let registrations: Vec<_> = windows
        .iter()
        .map(|(window, state)| (window.clone(), Arc::clone(state)))
        .collect();
    drop(windows);
    let window_count = registrations.len();
    let mut complete = true;
    let mut roots = Vec::new();
    let mut reports = Vec::new();
    for (window, state) in registrations {
        let registration = state.try_lock().ok().map(|state| state.clone());
        let report = match registration {
            Some(Registration::Ready { pid, created }) => match creation_time(pid) {
                Ok(current) if current == created => {
                    roots.push(pid);
                    json!({"window": window, "status": "available", "browserPid": pid})
                }
                Ok(_) => json!({"window": window, "status": "browser-replaced", "browserPid": pid}),
                Err(error) => {
                    json!({"window": window, "status": "unavailable", "browserPid": pid, "errorCode": error})
                }
            },
            Some(Registration::Failed { stage, error, pid }) => {
                json!({"window": window, "status": "unavailable", "stage": stage, "errorCode": error, "browserPid": pid})
            }
            Some(Registration::Pending) => json!({"window": window, "status": "pending"}),
            None => json!({"window": window, "status": "registry-busy"}),
        };
        complete &= report["status"] == "available";
        if reports.len() < 16 {
            reports.push(report);
        }
    }
    let status = if window_count == 0 {
        "awaiting-webview"
    } else if complete {
        "available"
    } else {
        "partial"
    };
    (
        roots,
        json!({"status": status, "windowCount": window_count, "omittedWindows": window_count.saturating_sub(reports.len()), "windows": reports}),
    )
}

#[cfg(test)]
mod tests;
