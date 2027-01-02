//! Articles that have a page of their own instead of the usual corridor.

use serde::{Deserialize, Serialize};
use std::str::FromStr;

/// What `scene` in `metadata.toml` can ask for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Scene {
    /// The night sky over Merzouga, which follows the text paragraph by
    /// paragraph.
    Endymion,
}

impl Scene {
    pub const ALL: [Scene; 1] = [Scene::Endymion];

    pub fn name(self) -> &'static str {
        match self {
            Scene::Endymion => "endymion",
        }
    }
}

impl FromStr for Scene {
    type Err = ();

    fn from_str(name: &str) -> Result<Self, ()> {
        let name = name.trim();
        Scene::ALL
            .into_iter()
            .find(|s| s.name().eq_ignore_ascii_case(name))
            .ok_or(())
    }
}
