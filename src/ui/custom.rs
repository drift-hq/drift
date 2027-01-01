use ratatui::buffer::Buffer;

use super::*;
use crate::config::theme::{
    literal, segment_color, Align, Colors, Node, Segment, Shade, Slot, Theme,
};

pub(super) fn draw_custom(f: &mut Frame, app: &mut App, area: Rect) {
    let Some(layout) = app.theme.layout.take() else {
        return;
    };
    let mut drawn = Drawn::default();
    scan(&layout, app.view.idx(), &mut drawn);
    draw_node(f, app, &layout, area, &drawn);
    if !drawn.status {
        draw_toast(f, app, area);
    }
    app.theme.layout = Some(layout);
}

#[derive(Default)]
struct Drawn {
    lyrics: bool,
    status: bool,
}

fn scan(node: &Node, tab: usize, drawn: &mut Drawn) {
    match node.on_tab(tab) {
        Node::Rows(slots) | Node::Columns(slots) => {
            for slot in slots {
                scan(split_slot(slot).1, tab, drawn);
            }
        }
        Node::Frame { child, .. } | Node::Style { child, .. } | Node::Margin { child, .. } => {
            scan(child, tab, drawn)
        }
        Node::Lyrics => drawn.lyrics = true,
        Node::Status => drawn.status = true,
        _ => {}
    }
}

fn split_slot(slot: &Slot) -> (Constraint, &Node) {
    match slot {
        Slot::Length(n, node) => (Constraint::Length(*n), node),
        Slot::Percent(n, node) => (Constraint::Percentage(*n), node),
        Slot::Min(n, node) => (Constraint::Min(*n), node),
        Slot::Fill(n, node) => (Constraint::Fill(*n), node),
    }
}

fn node_visible(app: &App, node: &Node) -> bool {
    match node.on_tab(app.view.idx()) {
        Node::Lyrics => app.lyrics_panel,
        Node::Frame { child, .. } | Node::Style { child, .. } | Node::Margin { child, .. } => {
            node_visible(app, child)
        }
        Node::Rows(slots) | Node::Columns(slots) => {
            slots.iter().any(|slot| node_visible(app, split_slot(slot).1))
        }
        _ => true,
    }
}

fn draw_node(f: &mut Frame, app: &mut App, node: &Node, area: Rect, drawn: &Drawn) {
    if area.is_empty() {
        return;
    }
    let node = node.on_tab(app.view.idx());
    if !node_visible(app, node) {
        return;
    }
    match node {
        Node::Rows(slots) | Node::Columns(slots) => {
            let slots: Vec<&Slot> = slots
                .iter()
                .filter(|slot| node_visible(app, split_slot(slot).1))
                .collect();
            let constraints = slots.iter().map(|slot| split_slot(slot).0);
            let split = if matches!(node, Node::Rows(_)) {
                Layout::vertical(constraints)
            } else {
                Layout::horizontal(constraints)
            };
            for (slot, part) in slots.iter().zip(split.split(area).iter()) {
                draw_node(f, app, split_slot(slot).1, *part, drawn);
            }
        }
        Node::Frame {
            title,
            footer,
            align,
            line,
            child,
        } => {
            let style = Style::new().fg(app.accent).bold();
            let mut block = panel_block(app)
                .title_alignment(alignment(*align))
                .title(Span::styled(title.as_str(), style))
                .title_bottom(Span::styled(footer.as_str(), style));
            if let Some(color) = line.as_deref().and_then(segment_color) {
                block = block.border_style(Style::new().fg(color));
            }
            let inner = block.inner(area);
            f.render_widget(block, area);
            draw_node(f, app, child, inner, drawn);
        }
        Node::List => {
            let list = if drawn.lyrics {
                area
            } else {
                split_lyrics_panel(f, app, area)
            };
            draw_view(f, app, list);
        }
        Node::Tabs => draw_panel_tabs(f, app, area),
        Node::Player => draw_panel_player(f, app, area),
        Node::NowPlaying => {
            if area.height >= 4 {
                draw_now_playing(f, app, area);
            }
        }
        Node::Cover => {
            if let Some(track) = playing_track(app) {
                draw_cover_art(f, app, &track.id, area, area);
            }
        }
        Node::Record => draw_record_pane(f, app, area),
        Node::Lyrics => draw_lyrics(f, app, area, LyricsLayout::Side),
        Node::Visualizer => draw_visualizer(f, app, area),
        Node::Queue => draw_queue_sidebar(f, app, area),
        Node::Controls => f.render_widget(Paragraph::new(dock_controls(app)), area),
        Node::Status => draw_panel_footer(f, app, area),
        Node::Progress {
            filled,
            head,
            empty,
        } => draw_bar(f, app, area, [filled, head, empty]),
        Node::Text { align, lines } => draw_text(f, app, area, *align, lines),
        Node::Style {
            colors,
            border,
            child,
        } => {
            let outer = app.ui.border;
            app.ui.border = border.unwrap_or(outer);
            draw_node(f, app, child, area, drawn);
            app.ui.border = outer;
            let shade = |shade: Option<Shade>| shade.map(|s| Shade(literal(s.0)));
            let colors = Colors {
                accent: shade(colors.accent),
                text: shade(colors.text),
                subtext: shade(colors.subtext),
                muted: shade(colors.muted),
                background: shade(colors.background),
                on_accent: shade(colors.on_accent),
                highlight: shade(colors.highlight),
                warning: shade(colors.warning),
                error: shade(colors.error),
                success: shade(colors.success),
                selection: shade(colors.selection),
            };
            repaint(f.buffer_mut(), area, &colors);
        }
        Node::Margin { x, y, child } => {
            draw_node(f, app, child, area.inner(Margin::new(*x, *y)), drawn);
        }
        Node::Pattern { glyph, fg } => {
            let row = glyph.repeat(usize::from(area.width) / cell_width(glyph).max(1));
            let color = fg.as_deref().and_then(segment_color);
            let lines = vec![Line::from(row); usize::from(area.height)];
            let style = color.map_or_else(dim, |color| Style::new().fg(color));
            f.render_widget(Paragraph::new(lines).style(style), area);
        }
        Node::PerTab { .. } | Node::Empty => {}
    }
}

fn playing_track(app: &App) -> Option<Track> {
    app.now_track()
        .filter(|_| app.play_state != PlayState::Stopped)
        .cloned()
}

fn draw_record_pane(f: &mut Frame, app: &App, area: Rect) {
    let rows = (area.width / 2).min(area.height);
    let record = Rect::new(
        area.x + (area.width - rows * 2) / 2,
        area.y + (area.height - rows) / 2,
        rows * 2,
        rows,
    );
    let track = playing_track(app);
    let ratio = track.as_ref().map(|t| progress_ratio(app, t));
    let cover = track
        .as_ref()
        .filter(|t| app.cover_id.as_deref() == Some(t.id.as_str()))
        .and(app.cover_thumb.as_ref());
    draw_record(f, record, cover, app.position * SPIN, ratio, app.accent);
}

fn progress_ratio(app: &App, track: &Track) -> f64 {
    let duration = track_duration(app, track);
    if duration > 0.0 {
        (app.position / duration).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

fn draw_bar(f: &mut Frame, app: &App, area: Rect, [filled, head, empty]: [&str; 3]) {
    let width = usize::from(area.width);
    let ratio = playing_track(app).map(|t| progress_ratio(app, &t));
    let cells = |glyph: &str| width / cell_width(glyph).max(1);
    let line = match ratio {
        Some(ratio) => {
            let done =
                ((ratio * width as f64) as usize).min(width.saturating_sub(cell_width(head)));
            let rest = width.saturating_sub(done + cell_width(head));
            Line::from(vec![
                Span::styled(
                    filled.repeat(done / cell_width(filled).max(1)),
                    Style::new().fg(app.accent),
                ),
                Span::styled(head.to_string(), Style::new().fg(Color::White).bold()),
                Span::styled(empty.repeat(rest / cell_width(empty).max(1)), dim()),
            ])
        }
        None => Line::styled(empty.repeat(cells(empty)), dim()),
    };
    f.render_widget(Paragraph::new(line), area);
}

fn draw_text(f: &mut Frame, app: &App, area: Rect, align: Align, lines: &[Vec<Segment>]) {
    let track = playing_track(app);
    let value = |name: &str| placeholder(app, track.as_ref(), name);
    let lines: Vec<Line> = lines
        .iter()
        .map(|segments| {
            Line::from_iter(segments.iter().filter_map(|segment| {
                let text = fill(&segment.text, value).or_else(|| segment.default.clone())?;
                let mut style = Style::new();
                if let Some(color) = segment.fg.as_deref().and_then(segment_color) {
                    style = style.fg(color);
                }
                if let Some(color) = segment.bg.as_deref().and_then(segment_color) {
                    style = style.bg(color);
                }
                if segment.bold {
                    style = style.bold();
                }
                if segment.italic {
                    style = style.italic();
                }
                Some(Span::styled(text, style))
            }))
        })
        .collect();
    f.render_widget(Paragraph::new(lines).alignment(alignment(align)), area);
}

fn alignment(align: Align) -> Alignment {
    match align {
        Align::Left => Alignment::Left,
        Align::Center => Alignment::Center,
        Align::Right => Alignment::Right,
    }
}

fn fill(template: &str, value: impl Fn(&str) -> String) -> Option<String> {
    let mut out = String::new();
    let mut rest = template;
    let (mut used, mut found) = (false, false);
    while let Some((before, after)) = rest.split_once('{') {
        let Some((name, tail)) = after.split_once('}') else {
            break;
        };
        let replacement = value(name);
        used = true;
        found |= !replacement.is_empty();
        out.push_str(before);
        out.push_str(&replacement);
        rest = tail;
    }
    out.push_str(rest);
    (!used || found).then_some(out)
}

fn placeholder(app: &App, track: Option<&Track>, name: &str) -> String {
    use crate::data::model::RepeatMode;

    let from_track = |get: &dyn Fn(&Track) -> String| track.map(get).unwrap_or_default();
    match name {
        "title" => from_track(&|t| t.title.clone()),
        "artist" => from_track(&|t| t.artist_names().join(", ")),
        "album" => from_track(&|t| t.album.clone().unwrap_or_default()),
        "elapsed" => from_track(&|_| fmt_time(app.position)),
        "duration" => from_track(&|t| match track_duration(app, t) {
            d if d > 0.0 => fmt_time(d),
            _ => "--:--".into(),
        }),
        "state" => match app.play_state {
            PlayState::Playing => "▶",
            PlayState::Paused => "⏸",
            PlayState::Loading => SPINNER[app.tick % SPINNER.len()],
            _ => "■",
        }
        .into(),
        "volume" => app.volume.to_string(),
        "remaining" => from_track(&|t| match track_duration(app, t) {
            d if d > 0.0 => fmt_time((d - app.position).max(0.0)),
            _ => String::new(),
        }),
        "percent" => from_track(&|t| format!("{:.0}%", progress_ratio(app, t) * 100.0)),
        "shuffle" if app.shuffle => "⇄".into(),
        "repeat" if app.repeat != RepeatMode::Off => format!("↻ {}", app.repeat.label()),
        "sleep" => app.sleep_label().unwrap_or_default(),
        "queue_pos" => app.current.map(|i| (i + 1).to_string()).unwrap_or_default(),
        "queue_len" => app.queue.len().to_string(),
        "liked" if track.is_some_and(|t| app.store.is_liked(&t.id)) => HEART.into(),
        _ => String::new(),
    }
}

pub(super) fn recolor(buf: &mut Buffer, theme: &Theme, accent: Color) {
    let mut colors = theme.colors.clone();
    colors.accent.get_or_insert(Shade(accent));
    let area = buf.area;
    repaint(buf, area, &colors);
    let plain = colors.background.map_or(Color::Reset, |shade| shade.0);
    for cell in &mut buf.content {
        if cell.bg == SELECTION_BG {
            cell.bg = plain;
        }
    }
    if theme.glyphs.is_empty() {
        return;
    }
    for cell in &mut buf.content {
        if let Some(glyph) = theme.glyphs.get(cell.symbol()) {
            cell.set_symbol(glyph);
        }
    }
}

fn repaint(buf: &mut Buffer, area: Rect, colors: &Colors) {
    let swap = |color: Color| {
        let slot = match color {
            Color::Reset => None,
            Color::Cyan => colors.accent,
            Color::White => colors.text,
            Color::Gray => colors.subtext,
            Color::DarkGray => colors.muted,
            Color::Black => colors.on_accent,
            Color::Yellow => colors.warning,
            Color::Red => colors.error,
            Color::Green => colors.success,
            LYRIC_HIGHLIGHT_BG => colors.highlight,
            SELECTION_BG => colors.selection,
            _ => None,
        };
        slot.map_or(color, |shade| shade.0)
    };
    for position in area.positions() {
        let Some(cell) = buf.cell_mut(position) else {
            continue;
        };
        cell.fg = match cell.fg {
            Color::Reset => colors.text.map_or(Color::Reset, |shade| shade.0),
            other => swap(other),
        };
        cell.bg = match cell.bg {
            Color::Reset => colors.background.map_or(Color::Reset, |shade| shade.0),
            other => swap(other),
        };
    }
}
