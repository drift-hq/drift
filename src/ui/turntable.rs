use super::*;

const VINYL: Color = Color::Rgb(24, 24, 28);
const GROOVE: Color = Color::Rgb(46, 46, 54);
const SHEEN: Color = Color::Rgb(84, 84, 96);
const RIM: Color = Color::Rgb(100, 100, 112);
const ARM: Color = Color::Rgb(205, 205, 212);
pub(super) const SPIN: f64 = 0.9;

pub(super) fn draw_turntable(f: &mut Frame, app: &mut App, area: Rect) {
    let foot_h = u16::from(app.ui.status_bar);
    let [tabs, body, foot] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(3),
        Constraint::Length(foot_h),
    ])
    .areas(area);
    draw_panel_tabs(f, app, tabs);

    if body.width >= 80 && body.height >= 18 {
        let deck_w = (body.width * 9 / 20).min(body.height.saturating_sub(7) * 2 + 4);
        let [deck, _, list] = Layout::horizontal([
            Constraint::Length(deck_w),
            Constraint::Length(2),
            Constraint::Min(40),
        ])
        .areas(body);
        draw_deck(f, app, deck);
        draw_list(f, app, list);
    } else {
        let bar = if body.height >= 8 { 3 } else { 0 };
        let [player, list] =
            Layout::vertical([Constraint::Length(bar), Constraint::Min(3)]).areas(body);
        if bar > 0 {
            draw_panel_player(f, app, player);
        }
        draw_list(f, app, list);
    }
    if foot_h > 0 {
        draw_panel_footer(f, app, foot);
    }
}

fn draw_list(f: &mut Frame, app: &mut App, area: Rect) {
    let lyrics_h = if app.lyrics_panel && area.height >= 14 {
        area.height * 2 / 5
    } else {
        0
    };
    let [list, lyrics] =
        Layout::vertical([Constraint::Min(3), Constraint::Length(lyrics_h)]).areas(area);
    draw_view(f, app, list);
    if lyrics_h > 0 {
        draw_lyrics(f, app, lyrics.inner(Margin::new(1, 1)), LyricsLayout::Side);
    }
}

fn draw_deck(f: &mut Frame, app: &mut App, area: Rect) {
    let rows = (area.width / 2).min(area.height.saturating_sub(7));
    let top = area.y + area.height.saturating_sub(rows + 7) / 2;
    let record = Rect::new(area.x + (area.width - rows * 2) / 2, top, rows * 2, rows);

    let track = app
        .now_track()
        .filter(|_| app.play_state != PlayState::Stopped)
        .cloned();
    let ratio = track.as_ref().map(|t| {
        let duration = track_duration(app, t);
        if duration > 0.0 {
            (app.position / duration).clamp(0.0, 1.0)
        } else {
            0.0
        }
    });
    let cover = track
        .as_ref()
        .filter(|t| app.cover_id.as_deref() == Some(t.id.as_str()))
        .and(app.cover_thumb.as_ref());
    draw_record(f, record, cover, app.position * SPIN, ratio, app.accent);

    let line = |i: u16| Rect::new(area.x, record.bottom() + i, area.width, 1);
    let width = usize::from(area.width);
    let mut put = |row: u16, text: Line<'static>| {
        f.render_widget(Paragraph::new(text).alignment(Alignment::Center), line(row));
    };
    let Some(track) = track else {
        put(1, Line::styled("Nothing playing", dim()));
        return;
    };
    let liked = app.store.is_liked(&track.id);
    let heart = if liked { format!(" {HEART}") } else { String::new() };
    put(
        1,
        Line::from(vec![
            Span::styled(
                truncate_cells(&track.title, width.saturating_sub(2)),
                Style::new().fg(Color::White).bold(),
            ),
            Span::styled(heart, liked_style()),
        ]),
    );
    put(
        2,
        Line::styled(
            truncate_cells(&track.artist_names().join(", "), width),
            Style::new().fg(app.accent),
        ),
    );
    if let LyricsState::Ready(lyrics) = &app.lyrics {
        if app.lyrics_id.as_deref() == Some(track.id.as_str()) && !app.lyrics_panel {
            if let Some(i) = lyrics.active(app.position) {
                let text = truncate_cells(&lyrics.lines[i].text, width);
                put(4, Line::styled(text, Style::new().fg(Color::Gray).italic()));
            }
        }
    }
    let duration = track_duration(app, &track);
    let total = if duration > 0.0 {
        fmt_time(duration)
    } else {
        "--:--".to_string()
    };
    put(
        5,
        Line::styled(format!("{} / {total}", fmt_time(app.position)), dim()),
    );
    put(6, dock_controls(app));
}

pub(super) fn draw_record(
    f: &mut Frame,
    area: Rect,
    cover: Option<&image::RgbImage>,
    angle: f64,
    ratio: Option<f64>,
    accent: Color,
) {
    if area.is_empty() {
        return;
    }
    let size = f64::from(area.width);
    let (cx, cy) = (size * 0.47, size * 0.5);
    let radius = size * 0.46;
    let label = radius * 0.42;
    let (sin, cos) = angle.sin_cos();
    let grid = (label * 2.0).ceil() as u32;

    let pivot = (size * 0.95, size * 0.07);
    let needle = match ratio {
        Some(r) => {
            let reach = radius * (0.92 - 0.42 * r);
            (cx + reach * 0.9, cy + reach * 0.436)
        }
        None => (size * 0.96, size * 0.72),
    };

    let pixel = |x: u16, y: u16| -> Option<Color> {
        let (px, py) = (f64::from(x) + 0.5, f64::from(y) + 0.5);
        if (px - needle.0).hypot(py - needle.1) < 1.3 {
            return Some(accent);
        }
        if (px - pivot.0).hypot(py - pivot.1) < size * 0.05
            || segment_distance((px, py), pivot, needle) < 0.6
        {
            return Some(ARM);
        }
        let (dx, dy) = (px - cx, py - cy);
        let dist = dx.hypot(dy);
        if dist > radius || dist < 0.9 {
            return None;
        }
        if dist <= label {
            let (rx, ry) = (dx * cos + dy * sin, dy * cos - dx * sin);
            return Some(match cover {
                Some(img) => {
                    let at = |v: f64| ((v + label).max(0.0) as u32).min(grid - 1);
                    sample_color(img, at(rx), at(ry), grid, grid)
                }
                None if ry.abs() < 0.8 && rx.abs() > label * 0.4 => Color::White,
                None => accent,
            });
        }
        if dist > radius - 1.0 {
            return Some(RIM);
        }
        let lit = (dy.atan2(dx) + 2.3).cos().abs() > 0.93;
        Some(match ((dist as u32).is_multiple_of(3), lit) {
            (true, true) => SHEEN,
            (true, false) | (false, true) => GROOVE,
            (false, false) => VINYL,
        })
    };

    let buf = f.buffer_mut();
    for row in 0..area.height {
        for col in 0..area.width {
            let (top, bottom) = (pixel(col, row * 2), pixel(col, row * 2 + 1));
            let (glyph, fg, bg) = match (top, bottom) {
                (Some(t), Some(b)) => ("▀", t, b),
                (Some(t), None) => ("▀", t, Color::Reset),
                (None, Some(b)) => ("▄", b, Color::Reset),
                (None, None) => continue,
            };
            buf[(area.x + col, area.y + row)]
                .set_symbol(glyph)
                .set_fg(fg)
                .set_bg(bg);
        }
    }
}

fn segment_distance(p: (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
    let (vx, vy) = (b.0 - a.0, b.1 - a.1);
    let len = vx * vx + vy * vy;
    let t = (((p.0 - a.0) * vx + (p.1 - a.1) * vy) / len.max(f64::EPSILON)).clamp(0.0, 1.0);
    (p.0 - a.0 - t * vx).hypot(p.1 - a.1 - t * vy)
}
