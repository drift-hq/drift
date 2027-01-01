use std::path::PathBuf;

use ratatui::style::Color;

use super::App;
use crate::config::theme::{self, Theme, ThemeFile, DEFAULT_THEME};

pub const ACCENT_SLOT: Color = Color::Cyan;

pub const CUSTOM_LAYOUT: u8 = 5;

impl App {
    pub(super) fn reload_theme(&mut self) {
        match self.theme_file.poll() {
            Some(Ok(theme)) => self.apply_theme(theme),
            Some(Err(e)) => self.error(e),
            None => {}
        }
    }

    /// Load the startup theme: `main` from config.toml, else theme.ron.
    pub(super) fn init_theme(&mut self, main: &str) {
        let main = main.trim();
        if !main.is_empty() && self.watch_theme(main).is_some() {
            return;
        }
        if !main.is_empty() {
            self.error(format!("config.toml [theme]: no theme named '{main}'"));
        }
        self.watch_theme(DEFAULT_THEME);
    }

    /// Every theme that can be picked. Read from disk each time, so new files
    /// show up without a restart.
    fn theme_list(&self) -> Vec<(String, Option<PathBuf>)> {
        let mut themes: Vec<(String, Option<PathBuf>)> = self
            .themes_dir
            .as_deref()
            .map(theme::list)
            .unwrap_or_default()
            .into_iter()
            .map(|(name, path)| (name, Some(path)))
            .collect();
        if !themes.iter().any(|(name, _)| name == DEFAULT_THEME) {
            themes.insert(0, (DEFAULT_THEME.into(), self.theme_path.clone()));
        }
        themes
    }

    /// Switch to the named theme and watch its file. False if there is none.
    /// A file that does not load is reported and still watched.
    fn watch_theme(&mut self, name: &str) -> Option<bool> {
        let Some((name, path)) = self.theme_list().into_iter().find(|t| t.0 == name) else {
            return None;
        };
        self.theme_name = name;
        self.theme_file = ThemeFile::new(path);
        match self.theme_file.poll() {
            Some(Ok(theme)) => self.show_theme(theme),
            /* keep the old look; saving a fixed file applies it */
            Some(Err(e)) => {
                self.error(e);
                return Some(false);
            }
            None => self.show_theme(Theme::default()),
        }
        Some(true)
    }

    /// Apply a newly picked theme, including its layout.
    fn show_theme(&mut self, theme: Theme) {
        if std::mem::take(&mut self.theme_opened_lyrics) {
            self.lyrics_panel = false;
        }
        let had_lyrics = self.lyrics_panel;
        let has_layout = theme.layout.is_some();
        let wants_lyrics = theme.has_lyrics_pane();
        self.apply_theme(theme);
        if has_layout {
            self.layout = CUSTOM_LAYOUT;
            self.lyrics_panel |= wants_lyrics;
        }
        self.theme_opened_lyrics = !had_lyrics && self.lyrics_panel;
    }

    pub(super) fn pick_theme(&mut self, name: &str) {
        match name {
            "next" => self.cycle_theme(1),
            "prev" => self.cycle_theme(-1),
            _ => match self.watch_theme(name) {
                Some(true) => self.info(format!("Theme: {name}")),
                Some(false) => {}
                None => self.error(format!("no theme named '{name}'")),
            },
        }
    }

    pub(super) fn cycle_theme(&mut self, step: isize) {
        let themes = self.theme_list();
        if themes.len() < 2 {
            self.info("No other themes: add .ron files to the themes folder");
            return;
        }
        let at = themes.iter().position(|t| t.0 == self.theme_name);
        let next = (at.unwrap_or(0) as isize + step).rem_euclid(themes.len() as isize);
        let name = &themes[next as usize].0;
        if self.watch_theme(name) == Some(true) {
            self.info(format!("Theme: {name}"));
        }
    }

    pub fn apply_theme(&mut self, theme: Theme) {
        match (&self.theme.layout, &theme.layout) {
            (None, Some(_)) => {
                self.layout = CUSTOM_LAYOUT;
                if theme.has_lyrics_pane() {
                    self.lyrics_panel = true;
                }
            }
            (_, None) if self.layout == CUSTOM_LAYOUT => self.layout = self.config_ui.layout,
            _ => {}
        }
        self.ui.border = theme.border.unwrap_or(self.config_ui.border);
        self.theme = theme;
        self.theme_generation = self.theme_generation.wrapping_add(1);
    }

    pub fn theme_accent(&self) -> Color {
        self.theme
            .colors
            .accent
            .map_or(self.config_ui.accent, |shade| shade.0)
    }

    pub fn layout_count(&self) -> u8 {
        if self.theme.layout.is_some() {
            CUSTOM_LAYOUT
        } else {
            CUSTOM_LAYOUT - 1
        }
    }
}
