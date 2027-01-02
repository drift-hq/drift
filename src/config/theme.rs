use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::time::SystemTime;

use ratatui::style::Color;
use ratatui::text::Span;
use serde::de::{self, Deserializer};
use serde::Deserialize;

use crate::config::Border;

pub const EXAMPLE: &str = include_str!("theme.ron");

pub const PLACEHOLDERS: &[&str] = &[
    "title",
    "artist",
    "album",
    "elapsed",
    "duration",
    "state",
    "volume",
    "shuffle",
    "repeat",
    "sleep",
    "queue_pos",
    "queue_len",
    "liked",
    "remaining",
    "percent",
];

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Theme {
    pub colors: Colors,
    pub border: Option<Border>,
    pub layout: Option<Node>,
    pub glyphs: HashMap<String, String>,
    pub columns: Vec<Column>,
    pub tabs: Vec<String>,
    pub visualizer: Bars,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Column {
    pub field: Field,
    pub width: Width,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub color: Option<String>,
}

#[derive(Debug, Clone, Copy, Deserialize)]
pub enum Field {
    Marker,
    Number,
    Title,
    Artist,
    Album,
    Duration,
    Liked,
}

#[derive(Debug, Clone, Copy, Deserialize)]
pub enum Width {
    Length(u16),
    Fill(u16),
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Bars {
    pub width: u16,
    pub gap: u16,
    pub colors: Vec<String>,
}

impl Default for Bars {
    fn default() -> Self {
        Bars {
            width: 2,
            gap: 1,
            colors: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Colors {
    pub accent: Option<Shade>,
    pub text: Option<Shade>,
    pub subtext: Option<Shade>,
    pub muted: Option<Shade>,
    pub background: Option<Shade>,
    pub on_accent: Option<Shade>,
    pub highlight: Option<Shade>,
    pub warning: Option<Shade>,
    pub error: Option<Shade>,
    pub success: Option<Shade>,
    pub selection: Option<Shade>,
}

#[derive(Debug, Clone, Copy)]
pub struct Shade(pub Color);

impl<'de> Deserialize<'de> for Shade {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let name = String::deserialize(deserializer)?;
        Color::from_str(&name)
            .map(Shade)
            .map_err(|_| de::Error::custom(format!("unknown color \"{name}\"")))
    }
}

#[derive(Debug, Clone, Deserialize)]
pub enum Node {
    Rows(Vec<Slot>),
    Columns(Vec<Slot>),
    Frame {
        #[serde(default)]
        title: String,
        #[serde(default)]
        footer: String,
        #[serde(default)]
        align: Align,
        #[serde(default)]
        line: Option<String>,
        child: Box<Node>,
    },
    List,
    Tabs,
    Player,
    NowPlaying,
    Cover,
    Record,
    Lyrics,
    Visualizer,
    Queue,
    Controls,
    Status,
    Progress {
        #[serde(default = "filled_glyph")]
        filled: String,
        #[serde(default = "head_glyph")]
        head: String,
        #[serde(default = "empty_glyph")]
        empty: String,
    },
    Text {
        #[serde(default)]
        align: Align,
        lines: Vec<Vec<Segment>>,
    },
    Style {
        #[serde(default)]
        colors: Box<Colors>,
        #[serde(default)]
        border: Option<Border>,
        child: Box<Node>,
    },
    Margin {
        #[serde(default)]
        x: u16,
        #[serde(default)]
        y: u16,
        child: Box<Node>,
    },
    Pattern {
        glyph: String,
        #[serde(default)]
        fg: Option<String>,
    },
    PerTab {
        #[serde(default)]
        results: Option<Box<Node>>,
        #[serde(default)]
        queue: Option<Box<Node>>,
        #[serde(default)]
        playlists: Option<Box<Node>>,
        #[serde(default)]
        recent: Option<Box<Node>>,
        #[serde(default)]
        top: Option<Box<Node>>,
        other: Box<Node>,
    },
    Empty,
}

impl Theme {
    pub fn has_lyrics_pane(&self) -> bool {
        self.layout.as_ref().is_some_and(Node::has_lyrics)
    }
}

impl Node {
    pub fn on_tab(&self, tab: usize) -> &Node {
        let Node::PerTab {
            results,
            queue,
            playlists,
            recent,
            top,
            other,
        } = self
        else {
            return self;
        };
        let chosen = [results, queue, playlists, recent, top]
            .get(tab)
            .and_then(|node| node.as_deref());
        chosen.unwrap_or(other).on_tab(tab)
    }

    pub fn has_lyrics(&self) -> bool {
        match self {
            Node::Lyrics => true,
            Node::Frame { child, .. } | Node::Style { child, .. } | Node::Margin { child, .. } => {
                child.has_lyrics()
            }
            Node::Rows(slots) | Node::Columns(slots) => slots.iter().any(|slot| {
                let (Slot::Length(_, node)
                | Slot::Percent(_, node)
                | Slot::Min(_, node)
                | Slot::Fill(_, node)) = slot;
                node.has_lyrics()
            }),
            Node::PerTab {
                results,
                queue,
                playlists,
                recent,
                top,
                other,
            } => [results, queue, playlists, recent, top]
                .into_iter()
                .flatten()
                .any(|node| node.has_lyrics())
                || other.has_lyrics(),
            _ => false,
        }
    }
}

fn filled_glyph() -> String {
    "━".into()
}

fn head_glyph() -> String {
    "●".into()
}

fn empty_glyph() -> String {
    "─".into()
}

#[derive(Debug, Clone, Deserialize)]
pub enum Slot {
    Length(u16, Node),
    Percent(u16, Node),
    Min(u16, Node),
    Fill(u16, Node),
}

#[derive(Debug, Clone, Copy, Default, Deserialize)]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Segment {
    pub text: String,
    #[serde(default)]
    pub default: Option<String>,
    #[serde(default)]
    pub fg: Option<String>,
    #[serde(default)]
    pub bg: Option<String>,
    #[serde(default)]
    pub bold: bool,
    #[serde(default)]
    pub italic: bool,
}

pub fn segment_color(name: &str) -> Option<Color> {
    let role = match name {
        "accent" => Color::Cyan,
        "text" => Color::White,
        "subtext" => Color::Gray,
        "muted" => Color::DarkGray,
        "warning" => Color::Yellow,
        "error" => Color::Red,
        "success" => Color::Green,
        "on_accent" => Color::Black,
        _ => return Color::from_str(name).ok().map(literal),
    };
    Some(role)
}

pub fn literal(color: Color) -> Color {
    let index = match color {
        Color::Black => 0,
        Color::Red => 1,
        Color::Green => 2,
        Color::Yellow => 3,
        Color::Blue => 4,
        Color::Magenta => 5,
        Color::Cyan => 6,
        Color::Gray => 7,
        Color::DarkGray => 8,
        Color::LightRed => 9,
        Color::LightGreen => 10,
        Color::LightYellow => 11,
        Color::LightBlue => 12,
        Color::LightMagenta => 13,
        Color::LightCyan => 14,
        Color::White => 15,
        other => return other,
    };
    Color::Indexed(index)
}

impl Theme {
    pub fn parse(source: &str) -> Result<Theme, String> {
        let options = ron::Options::default()
            .with_default_extension(ron::extensions::Extensions::IMPLICIT_SOME);
        let theme: Theme = options.from_str(source).map_err(|e| e.to_string())?;
        if let Some(layout) = &theme.layout {
            validate(layout)?;
        }
        for (from, to) in &theme.glyphs {
            if Span::raw(from).width() != 1 || Span::raw(to).width() != 1 {
                return Err(format!(
                    "glyph \"{from}\" and \"{to}\" must each be one cell wide"
                ));
            }
        }
        for color in theme.columns.iter().filter_map(|c| c.color.as_ref()) {
            if segment_color(color).is_none() {
                return Err(format!("unknown color \"{color}\""));
            }
        }
        let bars = &theme.visualizer;
        if !(1..=20).contains(&bars.width) || bars.gap > 20 {
            return Err("visualizer width must be 1 to 20 and gap at most 20".into());
        }
        if let Some(color) = bars.colors.iter().find(|c| segment_color(c).is_none()) {
            return Err(format!("unknown color \"{color}\""));
        }
        Ok(theme)
    }
}

fn validate(layout: &Node) -> Result<(), String> {
    #[derive(Default)]
    struct Count {
        list: usize,
        cover: usize,
        lyrics: usize,
    }

    fn walk(node: &Node, tab: usize, count: &mut Count) -> Result<(), String> {
        match node.on_tab(tab) {
            Node::Rows(slots) | Node::Columns(slots) => {
                for slot in slots {
                    let (Slot::Length(_, child)
                    | Slot::Percent(_, child)
                    | Slot::Min(_, child)
                    | Slot::Fill(_, child)) = slot;
                    walk(child, tab, count)?;
                }
            }
            Node::Frame {
                line: Some(line),
                child,
                ..
            } => {
                if segment_color(line).is_none() {
                    return Err(format!("unknown color \"{line}\""));
                }
                walk(child, tab, count)?;
            }
            Node::Frame { child, .. } | Node::Style { child, .. } | Node::Margin { child, .. } => {
                walk(child, tab, count)?
            }
            Node::Pattern { fg: Some(fg), .. } if segment_color(fg).is_none() => {
                return Err(format!("unknown color \"{fg}\""));
            }
            Node::List => count.list += 1,
            Node::Cover => count.cover += 1,
            Node::Lyrics => count.lyrics += 1,
            Node::Text { lines, .. } => {
                for segment in lines.iter().flatten() {
                    validate_segment(segment)?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    for tab in 0..5 {
        let mut count = Count::default();
        walk(layout, tab, &mut count)?;
        if count.list != 1 {
            return Err(format!(
                "layout needs exactly one List, found {}",
                count.list
            ));
        }
        if count.cover > 1 || count.lyrics > 1 {
            return Err("layout can hold only one Cover and one Lyrics".into());
        }
    }
    Ok(())
}

fn validate_segment(segment: &Segment) -> Result<(), String> {
    for color in [&segment.fg, &segment.bg].into_iter().flatten() {
        if segment_color(color).is_none() {
            return Err(format!("unknown color \"{color}\""));
        }
    }
    let mut rest = segment.text.as_str();
    while let Some((_, after)) = rest.split_once('{') {
        let Some((name, tail)) = after.split_once('}') else {
            break;
        };
        if !PLACEHOLDERS.contains(&name) {
            return Err(format!("unknown placeholder {{{name}}}"));
        }
        rest = tail;
    }
    Ok(())
}

/// The name for theme.ron (or the built-in look when there is none).
pub const DEFAULT_THEME: &str = "default";

/// The `.ron` files in `dir` as (name, path), sorted by name.
pub fn list(dir: &Path) -> Vec<(String, PathBuf)> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut themes: Vec<_> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "ron") && path.is_file())
        .filter_map(|path| Some((path.file_stem()?.to_str()?.to_string(), path)))
        .filter(|(name, _)| !name.starts_with('.'))
        .collect();
    themes.sort();
    themes
}

#[derive(Debug, Default)]
pub struct ThemeFile {
    path: Option<PathBuf>,
    modified: Option<SystemTime>,
}

impl ThemeFile {
    pub fn new(path: Option<PathBuf>) -> ThemeFile {
        ThemeFile {
            path,
            modified: None,
        }
    }

    pub fn poll(&mut self) -> Option<Result<Theme, String>> {
        let path = self.path.as_deref()?;
        let modified = fs::metadata(path).and_then(|m| m.modified()).ok();
        if modified == self.modified {
            return None;
        }
        self.modified = modified;
        Some(match modified {
            Some(_) => read(path),
            None => Ok(Theme::default()),
        })
    }
}

fn read(path: &Path) -> Result<Theme, String> {
    let file = path.file_name().unwrap_or_default().to_string_lossy();
    let source = fs::read_to_string(path).map_err(|e| format!("cannot read {file}: {e}"))?;
    Theme::parse(&source).map_err(|e| format!("{file}:{e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn example_theme_is_valid() {
        let theme = Theme::parse(EXAMPLE).unwrap();
        assert!(theme.layout.is_none());
        assert!(EXAMPLE.contains("// layout: Rows(["));
    }

    #[test]
    fn partial_theme_needs_no_some() {
        let theme = Theme::parse(r##"(colors: (accent: "#ff00aa"), border: rounded)"##).unwrap();
        assert_eq!(theme.colors.accent.unwrap().0, Color::Rgb(255, 0, 170));
        assert_eq!(theme.border, Some(Border::Rounded));
        assert!(theme.layout.is_none());
    }

    #[test]
    fn mistakes_are_reported() {
        for (source, expected) in [
            (r#"(colours: ())"#, "colours"),
            (r#"(colors: (accent: "blurple"))"#, "blurple"),
            ("(layout: Tabs)", "exactly one List"),
            ("(layout: Rows([Fill(1, List), Fill(1, List)]))", "found 2"),
            (
                r#"(layout: Rows([Fill(1, List), Length(1, Text(lines: [[(text: "{titel}")]]))]))"#,
                "{titel}",
            ),
        ] {
            let error = Theme::parse(source).unwrap_err();
            assert!(error.contains(expected), "{source}: {error}");
        }
    }

    #[test]
    fn literal_colors_stay_clear_of_theme_slots() {
        assert_eq!(segment_color("red"), Some(Color::Indexed(1)));
        assert_eq!(segment_color("error"), Some(Color::Red));
    }
}
