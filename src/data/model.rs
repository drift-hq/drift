use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Track {
    pub id: String,
    pub title: String,
    pub artist: String,
    /* individual credited artists when the source gave them to us */
    #[serde(default)]
    pub artists: Vec<String>,
    #[serde(default)]
    pub album: Option<String>,
    #[serde(default)]
    pub duration: Option<u32>,
}

impl Track {
    pub fn url(&self) -> String {
        format!("https://music.youtube.com/watch?v={}", self.id)
    }

    pub fn artist_names(&self) -> Vec<String> {
        if self.artists.is_empty() {
            split_artists(&self.artist)
        } else {
            self.artists.clone()
        }
    }

    pub fn label(&self) -> String {
        format!("{} — {}", self.title, self.artist)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Collection {
    pub browse_id: String,
    pub title: String,
    pub subtitle: String,
    pub artist: String,
}

const SEPARATORS: &[&str] = &[" feat. ", " feat ", " ft. ", " × "];

fn starts_with_ci(s: &str, prefix: &str) -> bool {
    s.get(..prefix.len())
        .is_some_and(|head| head.eq_ignore_ascii_case(prefix))
}

fn push_name(out: &mut Vec<String>, raw: &str) {
    let name = raw.trim();
    if !name.is_empty() && !out.iter().any(|o| o == name) {
        out.push(name.to_string());
    }
}

pub fn split_artists(credit: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = credit;
    while let Some((at, len)) = find_separator(rest) {
        push_name(&mut out, &rest[..at]);
        rest = &rest[at + len..];
    }
    push_name(&mut out, rest);
    out
}

fn find_separator(s: &str) -> Option<(usize, usize)> {
    s.char_indices().find_map(|(at, _)| {
        SEPARATORS
            .iter()
            .find(|sep| starts_with_ci(&s[at..], sep))
            .map(|sep| (at, sep.len()))
    })
}

pub fn is_valid_id(id: &str) -> bool {
    id.len() == 11
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

pub fn parse_clock(s: &str) -> Option<f64> {
    let s = s.trim().trim_end_matches('s');
    if s.is_empty() {
        return None;
    }
    let mut total = 0.0;
    for part in s.split(':') {
        let v: f64 = part.trim().parse().ok()?;
        if !v.is_finite() || v < 0.0 {
            return None;
        }
        total = total * 60.0 + v;
        if !total.is_finite() {
            return None;
        }
    }
    Some(total)
}

pub fn fmt_time(secs: f64) -> String {
    let s = if secs.is_finite() {
        secs.max(0.0) as u64
    } else {
        0
    };
    let (h, m, s) = (s / 3600, (s % 3600) / 60, s % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RepeatMode {
    Off,
    All,
    One,
}

impl RepeatMode {
    pub fn cycle(self) -> Self {
        match self {
            RepeatMode::Off => RepeatMode::All,
            RepeatMode::All => RepeatMode::One,
            RepeatMode::One => RepeatMode::Off,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            RepeatMode::Off => "off",
            RepeatMode::All => "all",
            RepeatMode::One => "one",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_parsing() {
        assert_eq!(parse_clock("3:45"), Some(225.0));
        assert_eq!(parse_clock("1:02:03"), Some(3723.0));
        assert_eq!(parse_clock("90"), Some(90.0));
        assert_eq!(parse_clock("abc"), None);
        assert_eq!(parse_clock("NaN"), None);
        assert_eq!(parse_clock("inf"), None);
        assert_eq!(parse_clock("1e308:0"), None);
        assert_eq!(fmt_time(225.0), "3:45");
        assert_eq!(fmt_time(3723.0), "1:02:03");
    }

    #[test]
    fn splits_on_credit_markers() {
        assert_eq!(split_artists("A feat. B"), ["A", "B"]);
        assert_eq!(split_artists("A Feat B FT. C"), ["A", "B", "C"]);
        assert_eq!(split_artists("Beyoncé × Jay-Z"), ["Beyoncé", "Jay-Z"]);
        assert_eq!(split_artists("A feat. A"), ["A"]);
    }

    #[test]
    fn keeps_ambiguous_punctuation_inside_names() {
        for name in [
            "Tyler, The Creator",
            "Earth, Wind & Fire",
            "Florence + The Machine",
            "Nick Cave & The Bad Seeds",
        ] {
            assert_eq!(split_artists(name), [name]);
        }
        assert_eq!(
            split_artists(" Tyler, The Creator ft. Kali Uchis "),
            ["Tyler, The Creator", "Kali Uchis"]
        );
        assert!(split_artists("  ").is_empty());
    }

    #[test]
    fn artist_names_prefers_structured_list() {
        let mut t = Track {
            id: "abcdefghijk".into(),
            title: "T".into(),
            artist: "Blood, Sweat & Tears".into(),
            artists: vec!["Blood, Sweat & Tears".into()],
            album: None,
            duration: None,
        };
        assert_eq!(t.artist_names(), ["Blood, Sweat & Tears"]);
        t.artists = vec!["A".into(), "B".into()];
        assert_eq!(t.artist_names(), ["A", "B"]);
    }

    #[test]
    fn ids() {
        assert!(is_valid_id("dQw4w9WgXcQ"));
        assert!(!is_valid_id("short"));
        assert!(!is_valid_id("dQw4w9WgXc&"));
    }
}
