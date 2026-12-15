use std::path::{Path, PathBuf};
use wb_ui::ThemeMode;

pub const MAX_RECENT: usize = 10;

/// Persistent user IDE preferences stored in `settings.json`.
#[derive(Debug, Clone)]
pub struct IdeSettings {
    pub theme: ThemeMode,
    storage_path: Option<PathBuf>,
}

impl Default for IdeSettings {
    fn default() -> Self {
        Self {
            theme: ThemeMode::ForgeLight,
            storage_path: None,
        }
    }
}

impl IdeSettings {
    pub fn load() -> Self {
        let Some(dir) = default_config_dir() else {
            return Self::default();
        };
        Self::load_from(dir.join("settings.json"))
    }

    pub fn load_from(path: PathBuf) -> Self {
        let theme = std::fs::read_to_string(&path)
            .ok()
            .and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok())
            .and_then(|v| v.get("theme").and_then(|t| t.as_str()).map(str::to_string))
            .map(|t| match t.trim().to_ascii_lowercase().as_str() {
                "dark" | "forgedark" => ThemeMode::ForgeDark,
                _ => ThemeMode::ForgeLight,
            })
            .unwrap_or(ThemeMode::ForgeLight);
        Self {
            theme,
            storage_path: Some(path),
        }
    }

    pub fn set_theme(&mut self, mode: ThemeMode) {
        self.theme = mode;
        self.save();
    }

    fn save(&self) {
        let Some(ref path) = self.storage_path else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let val = serde_json::json!({
            "theme": match self.theme {
                ThemeMode::ForgeDark => "dark",
                ThemeMode::ForgeLight => "light",
            }
        });
        if let Ok(json) = serde_json::to_string_pretty(&val) {
            let _ = std::fs::write(path, json);
        }
    }
}

/// Persistent MRU (most-recently-used) list of `.vbp` project paths.
#[derive(Debug, Default, Clone)]
pub struct RecentProjects {
    pub entries: Vec<PathBuf>,
    storage_path: Option<PathBuf>,
}

impl RecentProjects {
    pub fn load() -> Self {
        let Some(path) = default_recent_file() else {
            return Self::default();
        };
        Self::load_from(path)
    }

    pub fn load_from(path: PathBuf) -> Self {
        let entries = match std::fs::read_to_string(&path) {
            Ok(raw) => serde_json::from_str::<Vec<String>>(&raw)
                .unwrap_or_default()
                .into_iter()
                .map(PathBuf::from)
                .take(MAX_RECENT)
                .collect(),
            Err(_) => Vec::new(),
        };
        Self {
            entries,
            storage_path: Some(path),
        }
    }

    pub fn record(&mut self, vbp_path: &Path) {
        let normalized = normalize_path(vbp_path);
        self.entries
            .retain(|p| !paths_match(p, &normalized));
        self.entries.insert(0, normalized);
        self.entries.truncate(MAX_RECENT);
        self.save();
    }

    pub fn remove(&mut self, vbp_path: &Path) {
        let normalized = normalize_path(vbp_path);
        let before = self.entries.len();
        self.entries
            .retain(|p| !paths_match(p, vbp_path) && !paths_match(p, &normalized));
        if self.entries.len() != before {
            self.save();
        }
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.save();
    }

    pub fn display_label(path: &Path) -> String {
        let stem = path
            .file_stem()
            .or_else(|| path.file_name())
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| path.display().to_string());
        let parent = path
            .parent()
            .and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_string()))
            .or_else(|| path.parent().map(|p| p.display().to_string()))
            .filter(|s| !s.is_empty());
        match parent {
            Some(dir) => format!("{stem}  —  {dir}"),
            None => stem,
        }
    }

    fn save(&self) {
        let Some(ref path) = self.storage_path else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let strings: Vec<String> = self
            .entries
            .iter()
            .map(|p| p.to_string_lossy().to_string())
            .collect();
        if let Ok(json) = serde_json::to_string_pretty(&strings) {
            let _ = std::fs::write(path, json);
        }
    }
}

fn normalize_path(p: &Path) -> PathBuf {
    std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf())
}

fn paths_match(a: &Path, b: &Path) -> bool {
    if cfg!(windows) {
        a.to_string_lossy().eq_ignore_ascii_case(&b.to_string_lossy())
    } else {
        a == b
    }
}

pub fn default_config_dir() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        std::env::var_os("APPDATA")
            .map(|d| PathBuf::from(d).join("WolfBasic"))
            .or_else(|| {
                std::env::var_os("USERPROFILE").map(|h| PathBuf::from(h).join(".wolfbasic"))
            })
    }
    #[cfg(target_os = "macos")]
    {
        std::env::var_os("HOME").map(|h| {
            PathBuf::from(h)
                .join("Library")
                .join("Application Support")
                .join("WolfBasic")
        })
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(|d| PathBuf::from(d).join("wolfbasic"))
            .or_else(|| {
                std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config").join("wolfbasic"))
            })
    }
}

pub fn default_recent_file() -> Option<PathBuf> {
    default_config_dir().map(|d| d.join("recent_projects.json"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recent_projects_records_dedupes_caps_and_persists() {
        let dir = std::env::temp_dir().join(format!("wb_recent_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let store = dir.join("recent_projects.json");

        let mut rec = RecentProjects::load_from(store.clone());
        assert!(rec.entries.is_empty());

        for i in 1..=12 {
            let p = dir.join(format!("Proj{i}")).join(format!("App{i}.vbp"));
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(&p, "Type=Exe\n").unwrap();
            rec.record(&p);
        }
        assert_eq!(rec.entries.len(), MAX_RECENT);
        assert!(rec.entries[0].ends_with("App12.vbp"));
        assert!(!rec.entries.iter().any(|p| p.ends_with("App1.vbp")));
        assert!(!rec.entries.iter().any(|p| p.ends_with("App2.vbp")));

        // Re-recording App5 moves it to front without increasing count
        let p5 = dir.join("Proj5").join("App5.vbp");
        rec.record(&p5);
        assert_eq!(rec.entries.len(), MAX_RECENT);
        assert!(rec.entries[0].ends_with("App5.vbp"));

        // Persists cleanly to JSON and reloads
        let reloaded = RecentProjects::load_from(store);
        assert_eq!(reloaded.entries, rec.entries);

        // Remove and clear
        let mut rec2 = reloaded;
        rec2.remove(&p5);
        assert_eq!(rec2.entries.len(), MAX_RECENT - 1);
        assert!(!rec2.entries.iter().any(|p| p.ends_with("App5.vbp")));

        rec2.clear();
        assert!(rec2.entries.is_empty());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ide_settings_persists_light_and_dark_theme() {
        let dir = std::env::temp_dir().join(format!("wb_settings_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let store = dir.join("settings.json");

        let mut cfg = IdeSettings::load_from(store.clone());
        assert_eq!(cfg.theme, ThemeMode::ForgeLight);

        cfg.set_theme(ThemeMode::ForgeDark);
        let reloaded_dark = IdeSettings::load_from(store.clone());
        assert_eq!(reloaded_dark.theme, ThemeMode::ForgeDark);

        cfg.set_theme(ThemeMode::ForgeLight);
        let reloaded_light = IdeSettings::load_from(store);
        assert_eq!(reloaded_light.theme, ThemeMode::ForgeLight);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
