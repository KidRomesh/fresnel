//! Scenes: a few settings changed together. What a scene leaves out stays as it is.
use crate::bar::Layout;
use crate::palette::Mode;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const NAMES: [&str; 3] = ["work", "gaming", "night"];

#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Scene {
    pub layout: Option<Layout>,
    pub mode: Option<Mode>,
    pub glass: Option<u8>,
    pub tiling: Option<bool>,
    pub wallpaper: Option<PathBuf>,
    pub vitals: Option<bool>,
    pub note: Option<bool>,
    pub sky: Option<bool>,
    pub weather: Option<bool>,
}

/// What a scene does until you save your own version of it.
pub fn standard(name: &str) -> Scene {
    match name {
        "work" => Scene {
            layout: Some(Layout::Classic),
            tiling: Some(true),
            note: Some(true),
            ..Scene::default()
        },
        // Nothing in the way, nothing on the desktop that wakes up.
        "gaming" => Scene {
            layout: Some(Layout::Focus),
            tiling: Some(false),
            note: Some(false),
            sky: Some(false),
            weather: Some(false),
            vitals: Some(true),
            ..Scene::default()
        },
        _ => Scene {
            layout: Some(Layout::Islands),
            mode: Some(Mode::Dark),
            glass: Some(65),
            tiling: Some(false),
            note: Some(false),
            sky: Some(true),
            // One of ours, if they are installed.
            wallpaper: Some("Violet Night".into()),
            ..Scene::default()
        },
    }
}
