use super::*;

pub(super) fn check_pending_playback_events(app: &mut App) {
    app.queue = vec![track("aaaaaaaaaaa", "A"), track("bbbbbbbbbbb", "B")];
    app.current = Some(0);
    app.on_radio = false;
    app.want = Some("aaaaaaaaaaa".into());
    app.play_state = PlayState::Loading;
    app.position = 0.0;
    app.duration = 100.0;
    app.fail_streak = 0;
    let recorded = app.history_data.entries.len();
    app.on_player(PlayerEvent::EndOfFile);
    app.on_player(PlayerEvent::Position(Some(90.0)));
    app.on_player(PlayerEvent::Duration(Some(500.0)));
    app.on_player(PlayerEvent::FileLoaded);
    app.on_player(PlayerEvent::LoadError("previous track failed".into()));
    assert_eq!(app.current, Some(0));
    assert!(app.play_state == PlayState::Loading);
    assert_eq!(
        (app.position, app.duration, app.fail_streak),
        (0.0, 100.0, 0)
    );
    assert_eq!(app.history_data.entries.len(), recorded);

    app.on_player(PlayerEvent::Died);
    assert!(app.play_state == PlayState::Loading);
    app.resume = Some(("aaaaaaaaaaa".into(), 25.0));
    app.stop_playback();
    app.on_player(PlayerEvent::FileLoaded);
    app.on_player(PlayerEvent::EndOfFile);
    assert!(app.play_state == PlayState::Stopped);
    assert!(app.want.is_none() && app.resume.is_none());
    assert_eq!(app.history_data.entries.len(), recorded);
}

pub(super) fn check_stale_stream_retry(app: &mut App) {
    let id = "staleeeeeee";
    let stream = Stream {
        url: "http://x".into(),
        user_agent: None,
    };
    app.queue = vec![track(id, "A"), track("bbbbbbbbbbb", "B")];
    app.current = Some(0);
    app.on_radio = false;
    app.want = None;
    app.recovery = None;
    app.fail_streak = 0;
    app.play_state = PlayState::Loading;

    ytdlp::cache_put(id, stream.clone(), Duration::from_secs(60));
    app.on_player(PlayerEvent::LoadError("HTTP error 403".into()));
    assert_eq!(app.current, Some(0));
    assert_eq!(app.want.as_deref(), Some(id));
    assert_eq!(app.fail_streak, 0);

    // The fresh link fails too: download the song instead.
    app.want = None;
    ytdlp::cache_put(id, stream.clone(), Duration::from_secs(60));
    app.on_player(PlayerEvent::LoadError("HTTP error 403".into()));
    assert_eq!(app.current, Some(0));
    assert_eq!(app.want.as_deref(), Some(id));
    assert_eq!(app.fail_streak, 0);

    // Nothing left to try: skip, and leave nothing bad in the cache.
    app.want = None;
    ytdlp::cache_put(id, stream, Duration::from_secs(60));
    app.on_player(PlayerEvent::LoadError("HTTP error 403".into()));
    assert_eq!(app.current, Some(1));
    assert_eq!(app.fail_streak, 1);
    assert!(!ytdlp::forget_stream(id));
    app.stop_playback();
}

pub(super) fn check_previous_position_is_ignored(app: &mut App) {
    let id = "slowloading";
    app.queue = vec![track(id, "A")];
    app.current = Some(0);
    app.on_radio = false;
    app.want = None;
    app.recovery = None;
    app.resume = None;
    app.position = 0.0;
    app.play_state = PlayState::Loading;

    // A late report from the song before, then the new stream is refused.
    app.on_player(PlayerEvent::Position(Some(40.0)));
    app.on_player(PlayerEvent::LoadError("HTTP error 403".into()));
    assert_eq!(app.position, 0.0);
    assert!(app.resume.is_none(), "the new song must start from 0:00");
    app.stop_playback();
}

pub(super) fn check_cut_off_stream_resumes(app: &mut App) {
    let id = "cutoffsongs";
    app.queue = vec![track(id, "A"), track("bbbbbbbbbbb", "B")];
    app.current = Some(0);
    app.on_radio = false;
    app.want = None;
    app.recovery = None;
    app.play_state = PlayState::Playing;
    app.position = 30.0;
    app.duration = 100.0;
    let stream = Stream {
        url: "http://x".into(),
        user_agent: None,
    };
    ytdlp::cache_put(id, stream, Duration::from_secs(60));

    app.on_player(PlayerEvent::EndOfFile);
    assert_eq!(app.current, Some(0));
    assert_eq!(app.want.as_deref(), Some(id));
    assert_eq!(app.resume, Some((id.to_string(), 30.0)));
    app.stop_playback();
}

pub(super) fn check_sleep_timer(app: &mut App) {
    app.queue = vec![track("aaaaaaaaaaa", "A"), track("bbbbbbbbbbb", "B")];
    app.current = Some(0);
    app.on_radio = false;
    app.want = None;
    app.play_state = PlayState::Playing;

    app.run_command("sleep 30");
    assert!(matches!(app.sleep, Some(Sleep::At(_))));
    assert!(app.sleep_label().is_some_and(|l| l.ends_with('m')));
    app.run_command("sleep off");
    assert!(app.sleep.is_none());

    app.sleep = Some(Sleep::At(Instant::now()));
    app.check_sleep();
    assert!(app.play_state == PlayState::Stopped);
    assert!(app.sleep.is_none());

    app.run_command("sleep song");
    assert!(app.sleep.is_none());

    app.play_state = PlayState::Playing;
    app.run_command("sleep song");
    assert_eq!(app.sleep, Some(Sleep::AfterSong));
    app.on_player(PlayerEvent::EndOfFile);
    assert!(app.play_state == PlayState::Stopped);
    assert!(app.sleep.is_none());
}

pub(super) fn check_playlist_playback(app: &mut App) {
    app.queue.clear();
    app.current = None;
    app.played.clear();
    app.store.playlists.insert(
        "run".into(),
        vec![
            track("rrrrrrrrrr1", "R1"),
            track("rrrrrrrrrr2", "R2"),
            track("rrrrrrrrrr3", "R3"),
        ],
    );

    app.set_view(View::Playlists);
    app.open = Some("run".into());
    app.pl_state.select(Some(0));
    press(app, KeyCode::Enter);
    assert!(app.queue.is_empty());
    assert_eq!(now_title(app), Some("R1"));

    app.enqueue(track("qqqqqqqqqq1", "Q1"));
    app.advance(true);
    assert_eq!(now_title(app), Some("Q1"));
    app.advance(true);
    assert_eq!(now_title(app), Some("R2"));
    app.advance(true);
    assert_eq!(now_title(app), Some("R3"));
    assert_eq!(app.queue.len(), 1);

    app.repeat = RepeatMode::All;
    app.advance(true);
    assert_eq!(now_title(app), Some("R1"));
    app.repeat = RepeatMode::Off;

    app.open = None;
    let i = app.store.playlists.keys().position(|k| k == "run").unwrap();
    app.activate_at(View::Playlists, i);
    assert_eq!(now_title(app), Some("R1"));
    assert_eq!(app.queue.len(), 1);

    app.shuffle = true;
    app.advance(true);
    let first = app.result_cursor.unwrap();
    app.advance(true);
    let second = app.result_cursor.unwrap();
    assert!(first != 0 && second != 0 && first != second);
    app.advance(true);
    assert_eq!(app.result_cursor, Some(second));
    app.shuffle = false;
}

pub(super) fn check_fail_streak_reset(app: &mut App) {
    app.fail_streak = 3;
    app.stop_playback();
    assert_eq!(app.fail_streak, 0);
}

pub(super) fn check_volume_nan(app: &mut App) {
    app.volume = 40;
    app.status = None;
    app.set_volume(Amount::Abs(f64::NAN));
    assert_eq!(app.volume, 40);
    assert!(app
        .status
        .as_ref()
        .is_some_and(|status| status.level == Level::Error));
}

pub(super) fn check_late_mode_changes(app: &mut App) {
    use crate::app::crossfade::Next;
    use crate::app::navigation::Pick;
    use crate::config::Crossfade;

    app.queue = vec![track("aaaaaaaaaaa", "A"), track("bbbbbbbbbbb", "B")];
    app.current = Some(0);
    app.on_radio = false;
    app.shuffle = false;
    app.repeat = RepeatMode::Off;
    app.sleep = None;
    app.want = None;
    app.xfade = None;
    app.play_state = PlayState::Playing;
    app.duration = 100.0;
    app.position = 99.0;
    app.crossfade = Crossfade {
        enabled: true,
        min_track: 0.0,
        ..Crossfade::default()
    };
    app.sync_upcoming();

    // "Stop after this song" set after the next song was already picked.
    app.xf_state = Next::Picked(Pick::Queue(1));
    app.sleep = Some(Sleep::AfterSong);
    app.check_crossfade();
    assert_eq!(app.current, Some(0));

    // A queue edit throws the old pick away.
    app.sleep = None;
    app.sync_upcoming();
    app.xf_state = Next::Picked(Pick::Queue(1));
    app.play_next(track("ccccccccccc", "C"));
    app.sync_upcoming();
    assert!(matches!(app.xf_state, Next::Idle));
    app.crossfade.enabled = false;
}

pub(super) fn check_restored_position(app: &mut App) {
    app.queue = vec![track("aaaaaaaaaaa", "A")];
    app.current = Some(0);
    app.on_radio = false;
    app.play_state = PlayState::Stopped;
    app.position = 0.0;
    app.resume = Some(("aaaaaaaaaaa".into(), 42.0));
    assert_eq!(app.session_position(), 42.0);
    app.resume = None;
    assert_eq!(app.session_position(), 0.0);
}
