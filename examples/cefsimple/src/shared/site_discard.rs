//! Test-only SiteCheck command 84. No dialog, no independent discard policy.
use super::*;
use serde_json::{Value, json};

pub(super) fn publish(report: &mut Value, result: Option<&Value>) {
    if let Some(value) = result {
        report["discard_result"] = value.clone();
    }
}

pub(super) fn execute(s: &State, cmd: &Value, enabled: bool) -> Option<Value> {
    if !enabled {
        return None;
    }
    let invalid = || Some(json!({"ok":false, "error":"InvalidArguments"}));
    let (Some(id), Some(force)) = (cmd["tab_id"].as_u64(), cmd["force"].as_bool()) else {
        return invalid();
    };
    let confirmed = match cmd.get("confirmed") {
        None => false,
        Some(Value::Bool(value)) if force || !*value => *value,
        _ => return invalid(),
    };

    let result = if confirmed {
        // Snapshot only current Strong reasons. The normal confirmed path rechecks
        // document identity, lifecycle, Blocking and any newly appearing reasons.
        let consent = {
            let d = s.borrow();
            d.tabs.iter().find(|t| t.id == id).map(|t| Consent {
                id,
                generation: t.generation,
                token: t.scroll.token,
                reasons: protection::protections_for(&d, t)
                    .into_iter()
                    .filter_map(|(r, level)| {
                        (level == discard_guard::ProtectionLevel::Strong).then_some(r)
                    })
                    .collect(),
            })
        };
        match consent {
            Some(ticket) => request_discard_confirmed(s, ticket),
            // Let the normal path classify Missing / Closing and record failures.
            None => request_discard(s, id, true),
        }
    } else {
        request_discard(s, id, force)
    };
    Some(match result {
        Ok(()) => json!({"ok":true}),
        Err(DiscardError::Blocked(r)) => {
            json!({"ok":false, "error":"Blocked", "reason":format!("{r:?}")})
        }
        Err(DiscardError::NeedsConfirmation(reasons)) => {
            let names: Vec<_> = reasons.iter().map(|r| format!("{r:?}")).collect();
            json!({"ok":false, "error":"NeedsConfirmation", "reasons":names})
        }
        Err(DiscardError::Lifecycle(e)) => json!({"ok":false, "error":format!("{e:?}")}),
    })
}
