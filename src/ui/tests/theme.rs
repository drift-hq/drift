use super::*;
use crate::config::theme::{Theme, EXAMPLE};

fn render(app: &mut App, width: u16, height: u16) -> Terminal<TestBackend> {
    let mut term = Terminal::new(TestBackend::new(width, height)).unwrap();
    term.draw(|f| draw(f, app)).unwrap();
    term
}

#[test]
fn custom_layout_places_panes_and_fills_placeholders() {
    let mut app = panel_app();
    app.apply_theme(
        Theme::parse(
            r#"(layout: Rows([
                Length(1, Text(lines: [[
                    (text: "now {title}"),
                    (text: " on {album}"),
                    (text: " [{sleep}]"),
                ]])),
                Fill(1, List),
            ]))"#,
        )
        .unwrap(),
    );

    let rows = screen(&render(&mut app, 60, 10));

    assert_eq!(rows[0].trim_end(), "now Cover Song on Long Album");
    assert!(rows.iter().any(|row| row.contains("Second Song")));
}

#[test]
fn theme_colors_replace_the_built_in_ones() {
    let mut app = panel_app();
    app.apply_theme(
        Theme::parse(
            r##"(
                colors: (accent: "#010203", background: "#040506"),
                layout: Rows([
                    Length(1, Text(lines: [[
                        (text: "a", fg: "accent"),
                        (text: "b", fg: "cyan"),
                    ]])),
                    Fill(1, List),
                ]),
            )"##,
        )
        .unwrap(),
    );

    let term = render(&mut app, 60, 10);
    let buf = term.backend().buffer();

    assert_eq!(buf[(0, 0)].fg, Color::Rgb(1, 2, 3));
    assert_eq!(buf[(1, 0)].fg, Color::Indexed(6));
    assert_eq!(buf[(0, 0)].bg, Color::Rgb(4, 5, 6));
}

#[test]
fn removing_the_layout_returns_to_the_configured_one() {
    let mut app = panel_app();
    app.apply_theme(Theme::parse("(layout: Rows([Fill(1, List)]))").unwrap());
    assert_eq!(app.layout, 5);

    app.apply_theme(Theme::default());

    assert_ne!(app.layout, 5);
    assert_eq!(app.layout_count(), 4);
}

#[test]
fn border_none_draws_no_boxes() {
    let mut app = panel_app();
    app.apply_theme(Theme::parse("(border: none, layout: Rows([Fill(1, List)]))").unwrap());

    let rows = screen(&render(&mut app, 60, 10));

    assert!(!rows.concat().contains(['┌', '│', '└']));
}

#[test]
fn example_theme_survives_any_size() {
    let mut app = panel_app();
    app.apply_theme(Theme::parse(EXAMPLE).unwrap());
    for width in [1, 2, 20, 45, 100, 200] {
        for height in [1, 2, 5, 12, 24, 60] {
            render(&mut app, width, height);
        }
    }
}

#[test]
fn default_layout_panes_draw_in_a_custom_layout() {
    let mut app = panel_app();
    app.apply_theme(
        Theme::parse(
            "(layout: Rows([Length(1, Tabs), Fill(1, List), Length(4, NowPlaying)]))",
        )
        .unwrap(),
    );

    let rows = screen(&render(&mut app, 80, 24));
    let text = rows.join("\n");

    assert!(text.contains("Results"));
    assert!(text.contains("Second Song"));
    assert!(text.contains("Now Playing"));
}

#[test]
fn styled_sections_and_glyphs_apply_only_where_asked() {
    let mut app = panel_app();
    app.apply_theme(
        Theme::parse(
            r##"(glyphs: {"#": "@"}, layout: Rows([
                Length(1, Style(colors: (background: "#010203"), child: Pattern(glyph: "#"))),
                Fill(1, List),
            ]))"##,
        )
        .unwrap(),
    );

    let term = render(&mut app, 60, 10);
    let buf = term.backend().buffer();

    assert_eq!(buf[(0, 0)].symbol(), "@");
    assert_eq!(buf[(0, 0)].bg, Color::Rgb(1, 2, 3));
    assert_eq!(buf[(0, 1)].bg, Color::Reset);
}

#[test]
fn example_theme_is_valid() {
    Theme::parse(EXAMPLE).unwrap();
}

#[test]
fn example_theme_leaves_the_configured_layout_alone() {
    let mut app = panel_app();
    let layout = app.layout;
    app.apply_theme(Theme::parse(EXAMPLE).unwrap());
    assert_eq!(app.layout, layout);
}

#[test]
fn custom_columns_and_tab_names_replace_the_defaults() {
    let mut app = panel_app();
    app.apply_theme(
        Theme::parse(
            r#"(
                tabs: ["Find"],
                columns: [(field: Title, width: Fill(1), label: "Song")],
                layout: Rows([Length(1, Tabs), Fill(1, List)]),
            )"#,
        )
        .unwrap(),
    );

    let rows = screen(&render(&mut app, 60, 10));
    let text = rows.join("\n");

    assert!(rows[0].contains("Find"));
    assert!(text.contains("Song") && text.contains("Second Song"));
    assert!(!text.contains("Time"));
}

#[test]
fn each_tab_can_have_its_own_layout() {
    let mut app = panel_app();
    app.apply_theme(
        Theme::parse(
            r#"(layout: PerTab(
                results: Rows([Length(1, Text(lines: [[(text: "searching")]])), Fill(1, List)]),
                other: List,
            ))"#,
        )
        .unwrap(),
    );

    app.view = View::Results;
    assert!(screen(&render(&mut app, 60, 10))[0].contains("searching"));
    app.view = View::Queue;
    assert!(!screen(&render(&mut app, 60, 10))[0].contains("searching"));

    let error = Theme::parse("(layout: PerTab(queue: Tabs, other: List))").unwrap_err();
    assert!(error.contains("exactly one List"), "{error}");
}

#[test]
fn visualizer_bars_follow_the_theme() {
    let mut app = panel_app();
    app.apply_theme(
        Theme::parse("(visualizer: (width: 4, gap: 0), layout: Rows([Length(3, Visualizer), Fill(1, List)]))")
            .unwrap(),
    );
    app.play_state = PlayState::Paused;

    let rows = screen(&render(&mut app, 40, 12));

    assert!(rows[1].contains("▁▁▁▁▁▁▁▁"), "{}", rows[1]);
    assert!(Theme::parse("(visualizer: (width: 0))").is_err());
}

#[test]
fn frames_take_a_footer_and_empty_text_falls_back() {
    let mut app = panel_app();
    app.apply_theme(
        Theme::parse(
            r#"(layout: Rows([
                Length(1, Text(lines: [[(text: "{sleep}", default: "no timer")]])),
                Length(3, Frame(footer: "the end", child: Empty)),
                Fill(1, List),
            ]))"#,
        )
        .unwrap(),
    );

    let rows = screen(&render(&mut app, 60, 12));

    assert!(rows[0].contains("no timer"));
    assert!(rows[3].contains("the end"));
    let error = Theme::parse(r#"(layout: Frame(line: "blurple", child: List))"#).unwrap_err();
    assert!(error.contains("blurple"), "{error}");
}
