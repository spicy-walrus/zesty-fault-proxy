//! What the window wears: a mood for all of it, an edition for the brand. Kept here and not by the page, as the menu bar is there without a window.

use std::path::PathBuf;

use tauri::{State, Theme};

/// As look.css and look.ts name them.
const DARK: [&str; 10] = ["dark", "navy", "terminal", "dusk", "contrast", "tokyo", "graphite", "rust", "blueberry-dark", "chilli-dark"];
const LIGHT: [&str; 6] = ["cream", "citrus", "paper", "sunset", "blueberry-light", "chilli-light"];
pub const EDITIONS: [(&str, [u8; 3]); 4] = [("orange", [255, 159, 28]), ("lemon", [255, 212, 59]), ("lime", [139, 209, 47]), ("grapefruit", [255, 98, 72])];

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
pub struct Look {
    mood: String,
    edition: String,
    /// "Same as the Mac": the light mood and the dark one. `mood` counts only without it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pair: Option<(String, String)>,
}

/// The file with its two words, and two more with "Same as the Mac".
pub struct Worn(PathBuf);

impl Worn {
    pub fn open(folder: &std::path::Path) -> Self {
        Self(folder.join("look"))
    }

    /// None: nothing was chosen yet, or what is there is no look. Then the first of each is worn.
    fn kept(&self) -> Option<Look> {
        let text = std::fs::read_to_string(&self.0).ok()?;
        let words: Vec<&str> = text.trim().split(' ').collect();
        let (mood, edition, pair) = match words[..] {
            [mood, edition] => (mood, edition, None),
            [mood, edition, light, dark] => (mood, edition, Some((light.into(), dark.into()))),
            _ => return None,
        };
        let look = Look { mood: mood.into(), edition: edition.into(), pair };
        look.known().then_some(look)
    }

    /// The edition's colour, for the menu bar.
    pub fn brand(&self) -> [u8; 3] {
        let edition = self.kept().map(|look| look.edition);
        EDITIONS.iter().find(|(name, _)| Some(*name) == edition.as_deref()).map_or(EDITIONS[0].1, |(_, colour)| *colour)
    }

    /// The title bar goes with the mood. None: as the Mac, and the page hears from it which that is.
    pub fn theme(&self) -> Option<Theme> {
        match self.kept() {
            Some(Look { pair: Some(_), .. }) => None,
            Some(look) if LIGHT.contains(&look.mood.as_str()) => Some(Theme::Light),
            _ => Some(Theme::Dark),
        }
    }

    fn keep(&self, look: &Look) -> bool {
        look.known() && self.0.parent().is_none_or(|folder| std::fs::create_dir_all(folder).is_ok()) && std::fs::write(&self.0, format!("{} {}{}\n", look.mood, look.edition, look.pair.as_ref().map_or_else(String::new, |(light, dark)| format!(" {light} {dark}")))).is_ok()
    }
}

impl Look {
    fn known(&self) -> bool {
        DARK.iter().chain(&LIGHT).any(|m| *m == self.mood) && EDITIONS.iter().any(|(e, _)| *e == self.edition) && self.pair.as_ref().is_none_or(|(light, dark)| LIGHT.iter().any(|m| m == light) && DARK.iter().any(|m| m == dark))
    }
}

#[tauri::command]
pub fn look_kept(worn: State<'_, Worn>) -> Option<Look> {
    worn.kept()
}

/// The Dock's icon while the app runs, as the page drew it. `None`: the one the app was built with. If it can't be set, the Dock keeps what it has.
#[tauri::command]
pub fn dock(png: Option<Vec<u8>>, app: tauri::AppHandle) {
    #[cfg(target_os = "macos")]
    let _ = app.run_on_main_thread(move || {
        zesty_dock::set_icon(png.as_deref());
    });
    #[cfg(not(target_os = "macos"))]
    let _ = (app, png);
}

/// Whether the next start has it too.
#[tauri::command]
pub fn look_keep(look: Look, worn: State<'_, Worn>, window: tauri::Window) -> bool {
    let kept = worn.keep(&look);
    let _ = window.set_theme(worn.theme());
    kept
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_look_is_there_after_the_next_start_and_a_damaged_one_is_none() {
        let folder = std::env::temp_dir().join(format!("studio-look-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let look = |mood: &str, edition: &str| Look { mood: mood.into(), edition: edition.into(), pair: None };
        assert_eq!((Worn::open(&folder).kept(), Worn::open(&folder).brand(), Worn::open(&folder).theme()), (None, [255, 159, 28], Some(Theme::Dark)), "at first");
        assert!(Worn::open(&folder).keep(&look("cream", "lime")));
        assert_eq!((Worn::open(&folder).kept(), Worn::open(&folder).brand(), Worn::open(&folder).theme()), (Some(look("cream", "lime")), [139, 209, 47], Some(Theme::Light)));
        assert!(!Worn::open(&folder).keep(&look("mint", "lime")) && !Worn::open(&folder).keep(&look("cream", "")), "one that nobody can wear isn't kept");
        assert_eq!(Worn::open(&folder).kept(), Some(look("cream", "lime")));
        for damaged in ["", "cream", "cream lime more", "\u{0}\u{1} x", "lime cream"] {
            std::fs::write(folder.join("look"), damaged).unwrap();
            assert_eq!(Worn::open(&folder).kept(), None, "{damaged:?}");
        }
        std::fs::remove_dir_all(&folder).unwrap();
        std::fs::write(&folder, "").unwrap(); // no folder can be made here
        assert!(!Worn::open(&folder).keep(&look("cream", "lime")));
        std::fs::remove_file(&folder).unwrap();
    }

    #[test]
    fn with_same_as_the_mac_both_places_are_kept_and_the_window_is_left_to_the_mac() {
        let folder = std::env::temp_dir().join(format!("studio-follow-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let follow = |light: &str, dark: &str| Look { mood: "dark".into(), edition: "lime".into(), pair: Some((light.into(), dark.into())) };
        assert!(Worn::open(&folder).keep(&follow("paper", "blueberry-dark")));
        assert_eq!((Worn::open(&folder).kept(), Worn::open(&folder).theme()), (Some(follow("paper", "blueberry-dark")), None));
        assert!(!Worn::open(&folder).keep(&follow("rust", "dark")) && !Worn::open(&folder).keep(&follow("cream", "cream")), "each place takes its own kind");
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn it_knows_those_that_the_page_has() {
        let css = include_str!("../../src/look.css");
        for (edition, [r, g, b]) in EDITIONS {
            assert!(css.contains(&format!("[data-edition=\"{edition}\"] {{ --brand: #{r:02x}{g:02x}{b:02x}; }}")), "{edition}");
        }
        let light = css.lines().find(|l| l.starts_with(":is(")).unwrap();
        assert!(LIGHT.iter().all(|m| light.contains(m)) && !DARK.iter().any(|m| light.contains(m)));
        for (what, names) in [("mood", [&DARK[..], &LIGHT[..]].concat()), ("edition", EDITIONS.map(|(e, _)| e).to_vec())] {
            for name in &names {
                assert!(css.contains(&format!("[data-{what}=\"{name}\"] {{")), "{name}");
            }
            assert_eq!(css.lines().filter(|l| l.contains(&format!("[data-{what}=\"")) && l.ends_with('}')).count(), names.len());
        }
    }
}
