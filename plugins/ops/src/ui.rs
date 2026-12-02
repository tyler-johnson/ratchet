//! The board's panel (`docs/plugins.md` §13a): this machine's pause and the fleet's, with buttons to
//! pause and resume this machine, and the lines taken by hand, each given back by its taker. The
//! line's own operations (recheck, take, skip, now) are on the core's lines of work, beside Approve.

use crate::line::marks;
use crate::{pause, s, strs, when};
use client::Result;
use client::plugin::Plugin;
use serde_json::{Value as Json, json};

/// `query ui`: `{ panels: [...] }`.
pub fn panels(p: &mut Plugin) -> Result<Json> {
    let st = pause::state(p)?;
    let paused = st.get("paused").and_then(Json::as_bool) == Some(true);
    let here = st.get("local").is_some_and(|l| !l.is_null());
    let mut items = vec![json!({
        "title": if paused { "paused" } else { "not paused" },
        "detail": pause::line_of(&st),
        "tone": if paused { "person" } else { "ok" },
    })];
    for t in marks(p)?.takes {
        let seat = s(&t, "/seat").to_string();
        items.push(json!({
            "title": format!("{} taken by hand by {seat}", s(&t, "/proposal").get(2..12).unwrap_or("")),
            "detail": format!(
                "{} on {}, until {}",
                strs(t.get("actions")).join(", "),
                s(&t, "/machine"),
                when(t.get("until").and_then(Json::as_i64).unwrap_or(0))
            ),
            "tone": "person", "people": [seat],
            "actions": [{ "action": "give-back", "values": { "proposal": s(&t, "/proposal") } }],
        }));
    }
    let buttons = if here {
        vec![json!({ "action": "resume", "values": {} })]
    } else {
        vec![json!({ "action": "pause", "values": {} })]
    };
    Ok(json!({ "panels": [{
        "id": "controls", "type": "list", "title": "Pause and work by hand", "order": 12,
        "about": "whether this machine or the fleet claims new work, and the lines people took by hand",
        "items": items,
        "buttons": buttons,
        "actions": [
            { "id": "pause", "label": "Pause here", "command": ["pause", "{reason}"],
              "args": { "reason": { "type": "text", "input": true, "maxLength": 200, "label": "Why" } },
              "confirm": "Pause this machine? It claims no new work; running sessions go on.", "tone": "person" },
            { "id": "resume", "label": "Resume here", "command": ["resume"], "args": {},
              "confirm": "Resume this machine?", "tone": "person" },
            { "id": "give-back", "label": "Give back", "command": ["give-back", "{proposal}"],
              "args": { "proposal": { "type": "id", "maxLength": 66 } },
              "confirm": "Give this line back to the machines?", "tone": "person" },
        ],
    }] }))
}
