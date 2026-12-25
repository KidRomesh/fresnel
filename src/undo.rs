//! Taking changes back. Each step keeps only what that change touched, so
//! undoing it leaves everything you did since, or elsewhere, alone.
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::path::PathBuf;

/// Enough to get out of a bad evening.
const MOST: usize = 20;
/// Changes to the same thing within this many seconds are one, like a slider.
const SAME: u64 = 8;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Step {
    /// What a person would call it.
    pub what: String,
    /// The settings it touched, as they were.
    pub was: Map<String, Value>,
    /// The picture that hung before, if it changed.
    pub wall: Option<PathBuf>,
    pub at: u64,
    /// Things Plasma keeps itself (panel sizes, tray icons): the command that
    /// sets them back.
    #[serde(default)]
    pub back: Option<Vec<String>>,
    /// Where the panels you had arranged wait, after a clean slate.
    #[serde(default)]
    pub panels: Option<PathBuf>,
}

/// Settings nobody means when they say "undo".
const KEPT: [&str; 4] = ["favourites", "walls", "default_walls", "welcomed"];

/// What a command would change, in a person's words. None: nothing to undo.
pub fn name(args: &[&str]) -> Option<&'static str> {
    Some(match args {
        ["scene", _, "save" | "reset"] => "saved scene",
        ["scene", _] => "scene",
        ["wall", "next" | "previous" | "random"] | ["wall", "set", _] => "wallpaper",
        ["panels", _, "size", _] => "panel size",
        ["panels", _, "hide", _] => "panel hiding",
        ["tray", _, "show" | "tuck"] => "tray icon",
        ["place", "find", _] => return None,
        ["place", _, ..] => "place",
        ["set", key, _] => match *key {
            "mode" => "light and dark",
            "glass" => "glass",
            "apps" => "frost inside apps",
            "glow" => "light in the panels",
            "daylight" | "day-wallpaper" | "night-wallpaper" => "following the sun",
            "wallpaper" => "colours",
            "panels" => "panels",
            "layout" => "layout",
            "tiling" => "tiling",
            "vitals" | "vitals-side" | "vitals-hide" => "vitals",
            "note" | "note-size" => "note",
            "sky" | "sky-motion" | "sky-picture" => "sky",
            "weather" | "forecast" | "unit" => "weather",
            _ => return None,
        },
        _ => return None,
    })
}

/// The settings that differ, as they were before.
pub fn touched(before: &Value, after: &Value) -> Map<String, Value> {
    let (Some(b), Some(a)) = (before.as_object(), after.as_object()) else {
        return Map::new();
    };
    b.iter()
        .filter(|(k, v)| !KEPT.contains(&k.as_str()) && a.get(*k) != Some(v))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect()
}

/// Remember a change.
pub fn push(all: &mut Vec<Step>, step: Step) {
    if step.was.is_empty() && step.wall.is_none() && step.back.is_none() && step.panels.is_none() {
        return;
    }
    // A slider on its way: the first value is the one to go back to.
    if let Some(last) = all.last_mut()
        && last.wall.is_none()
        && step.wall.is_none()
        && last.panels.is_none()
        && step.panels.is_none()
        // The same panel, or none at all.
        && last.back.as_ref().map(|b| &b[..2]) == step.back.as_ref().map(|b| &b[..2])
        && last.what == step.what
        && last.was.keys().eq(step.was.keys())
        && step.at.saturating_sub(last.at) <= SAME
    {
        last.at = step.at;
        return;
    }
    all.push(step);
    let extra = all.len().saturating_sub(MOST);
    all.drain(..extra);
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn step(what: &str, was: Value, at: u64) -> Step {
        Step {
            what: what.into(),
            was: was.as_object().unwrap().clone(),
            wall: None,
            at,
            back: None,
            panels: None,
        }
    }

    #[test]
    fn each_panel_is_its_own_step() {
        let size = |id: &str, was: &str, at| Step {
            back: Some(["panels", id, "size", was].map(str::to_owned).to_vec()),
            ..step("panel size", json!({}), at)
        };
        let mut all = Vec::new();
        push(&mut all, size("7", "36", 1));
        push(&mut all, size("7", "40", 3));
        push(&mut all, size("8", "54", 4));
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].back.as_ref().unwrap()[3], "36");
    }

    #[test]
    fn only_what_changed_is_kept() {
        let before = json!({"glass": 40, "mode": "dark", "favourites": []});
        let after = json!({"glass": 70, "mode": "dark", "favourites": ["/a"]});
        assert_eq!(Value::from(touched(&before, &after)), json!({"glass": 40}));
        assert!(touched(&before, &before).is_empty());
    }

    #[test]
    fn a_slider_is_one_step_and_nothing_is_none() {
        let mut all = Vec::new();
        push(&mut all, step("glass", json!({"glass": 40}), 100));
        push(&mut all, step("glass", json!({"glass": 45}), 103));
        push(&mut all, step("glass", json!({"glass": 60}), 109));
        assert_eq!((all.len(), &all[0].was["glass"]), (1, &json!(40)));
        push(&mut all, step("glass", json!({"glass": 70}), 200));
        push(&mut all, step("sky", json!({"sky": false}), 201));
        push(&mut all, step("sky", json!({"sky_still": false}), 202));
        push(&mut all, step("sky", json!({}), 203));
        assert_eq!(all.len(), 4);
        for i in 0..40 {
            push(
                &mut all,
                step("note", json!({"note": true}), 1000 + i * 100),
            );
        }
        assert_eq!(all.len(), MOST);
    }

    #[test]
    fn questions_are_not_changes() {
        assert_eq!(name(&["place"]), None);
        assert_eq!(name(&["place", "find", "Chennai"]), None);
        assert_eq!(name(&["wall", "list", "--json"]), None);
        assert_eq!(name(&["wall", "favourite", "x"]), None);
        assert_eq!(name(&["set", "glass", "5"]), Some("glass"));
        assert_eq!(name(&["scene", "gaming"]), Some("scene"));
    }
}
