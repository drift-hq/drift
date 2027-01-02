use anyhow::Result;

use super::crossfade::Next;
use super::types::{Fallback, Recovery, Upcoming};
use super::{App, AppEvent, PlayState, Sleep};
use crate::config::Audio;
use crate::integrations::hooks::Event;
use crate::media::local;
use crate::data::model::{RepeatMode, Track};
use crate::media::player::{Player, PlayerEvent};
use crate::media::ytdlp;

/// A stream ending with more than this many seconds left was cut off.
const END_TOLERANCE: f64 = 10.0;

impl App {
    pub(super) fn ensure_player(&mut self) -> Result<&mut Player> {
        if let Some(p) = self.player.as_mut() {
            if !p.is_alive() {
                self.player = None;
            }
        }
        if self.player.is_none() {
            let p = self.spawn_player(self.volume)?;
            self.player = Some(p);
        }
        Ok(self.player.as_mut().expect("player was just created"))
    }

    /// Starts an mpv at `volume`. Its events carry a new generation, so those of
    /// the player it replaces (or fades out beside) are ignored.
    pub(super) fn spawn_player(&mut self, volume: u8) -> Result<Player> {
        self.player_gen += 1;
        let generation = self.player_gen;
        let tx = self.tx.clone();
        let mut p = Player::spawn(volume, move |ev| {
            let _ = tx.send(AppEvent::Player(generation, ev));
        })?;
        if self.speed != 1.0 {
            let _ = p.set_speed(self.speed);
        }
        Ok(p)
    }

    pub(super) fn with_player(&mut self, f: impl Fn(&mut Player) -> Result<()>) -> Result<()> {
        match self.ensure_player().and_then(&f) {
            Ok(()) => Ok(()),
            Err(error) => {
                // A running mpv that rejects a cmd needs
                // to be left alone, since restarting it drops the
                // loaded track while the state is still `playing`
                if self.player.as_mut().is_some_and(|p| p.is_alive()) {
                    return Err(error);
                }
                
                self.player = None;
                self.ensure_player().and_then(f)
            }
        }
    }

    pub(super) fn on_player(&mut self, ev: PlayerEvent) {
        // While resolving the next track, mpv can still report events for
        // the previous one. Those must not update or advance the new track.
        if (self.want.is_some() || self.play_state == PlayState::Stopped)
            && matches!(
                &ev,
                PlayerEvent::Position(_)
                    | PlayerEvent::Duration(_)
                    | PlayerEvent::FileLoaded
                    | PlayerEvent::EndOfFile
                    | PlayerEvent::LoadError(_)
            )
        {
            return;
        }
        match ev {
            // Until the new file has loaded, mpv may still be reporting the
            // previous song's position. Keeping it would make a retry start
            // the new song from there.
            PlayerEvent::Position(Some(p)) if self.play_state != PlayState::Loading => {
                self.position = p;
                self.check_crossfade();
            }
            PlayerEvent::Position(_) => {}
            PlayerEvent::Duration(Some(d)) => self.duration = d,
            PlayerEvent::Duration(None) => {}
            PlayerEvent::Paused(p) => match (self.play_state, p) {
                (PlayState::Playing, true) => self.play_state = PlayState::Paused,
                (PlayState::Paused, false) => self.play_state = PlayState::Playing,
                _ => {}
            },
            PlayerEvent::Volume(v) => {
                if !self.volume_events_ignored() {
                    self.volume = v.round().clamp(0.0, 130.0) as u8;
                }
            }
            PlayerEvent::FileLoaded => {
                self.play_state = PlayState::Playing;
                self.fail_streak = 0;
                self.track_ended = false;
                self.start_ramp();
                // Reloading a song the user was already hearing is not a new play.
                if !self.recovery.as_ref().is_some_and(|r| r.heard) {
                    self.record_play();
                    self.fire_hook(Event::SongStart);
                }
                self.prefetch_next();
                self.queue_next();
                if let Some((id, pos)) = self.resume.take() {
                    let ok = self.now_track().is_some_and(|t| {
                        t.id == id && t.duration.is_none_or(|d| pos < f64::from(d) - 1.0)
                    });
                    if ok && pos > 1.0 {
                        let _ = self.with_player(|p| p.seek_absolute(pos));
                        self.position = pos;
                    }
                }
            }
            PlayerEvent::EndOfFile => {
                if self.play_state != PlayState::Stopped {
                    // mpv reports a stream the server cut off as a normal end.
                    if self.stream_cut_short() {
                        self.finish_fade();
                        if self.recover_stream() {
                            return;
                        }
                    }
                    self.track_ended = true;
                    self.recovery = None;
                    self.fire_hook(Event::SongEnd);
                    if self.sleep == Some(Sleep::AfterSong) {
                        self.stop_playback();
                        self.info("Sleep timer: playback stopped");
                    } else if !self.enter_queued() {
                        self.advance(true);
                    }
                }
            }
            PlayerEvent::LoadError(msg) => {
                self.finish_fade();
                if self.recover_stream() {
                    return;
                }
                let name = self.now_track().map(Track::label).unwrap_or_default();
                self.fail_streak = self.fail_streak.saturating_add(1);
                if self.fail_streak >= 3 {
                    self.stop_playback();
                    self.error(format!("Playback failed 3 times in a row: {msg}"));
                } else {
                    self.error(format!(
                        "Can't play \u{201c}{name}\u{201d} ({msg}) — skipping"
                    ));
                    self.advance(true);
                }
            }
            PlayerEvent::Died => {
                self.player = None;
                self.finish_fade();
                self.queued = None;
                self.gapless_want = None;
                if self.play_state != PlayState::Stopped && self.want.is_none() {
                    self.play_state = PlayState::Stopped;
                    self.error("mpv exited unexpectedly; it will restart on next play");
                }
            }
        }
    }

    fn stream_cut_short(&self) -> bool {
        matches!(self.play_state, PlayState::Playing | PlayState::Paused)
            && self.duration > 0.0
            && self.position < self.duration - END_TOLERANCE
            && self
                .now_track()
                .is_some_and(|track| ytdlp::has_stream(&track.id))
    }

    /// Reloads the current song by the next fallback, keeping its position.
    /// Returns `false` once there is nothing left to try.
    fn recover_stream(&mut self) -> bool {
        let Some(id) = self.now_track().map(|track| track.id.clone()) else {
            return false;
        };
        // Forget the URL even when giving up, so picking the song again works.
        ytdlp::forget_stream(&id);
        if local::is_local_id(&id) {
            return false;
        }
        let previous = self.recovery.as_ref().filter(|r| r.id == id);
        let fallback = match previous.map(|r| r.fallback) {
            None => Fallback::AlternateLink,
            Some(Fallback::AlternateLink) => Fallback::Download,
            Some(Fallback::Download) => return false,
        };
        let audible = matches!(self.play_state, PlayState::Playing | PlayState::Paused);
        let heard = previous.is_some_and(|r| r.heard) || (audible && self.position > 0.0);
        if self.position > 0.0 {
            self.resume = Some((id.clone(), self.position));
        }
        // After a mid-song failure mpv may move on to an appended song while
        // the fallback is still being fetched.
        if audible {
            if let Some(player) = self.player.as_mut() {
                // A dead mpv is restarted by the load that follows.
                let _ = player.stop();
            }
        }
        self.recovery = Some(Recovery {
            id: id.clone(),
            fallback,
            heard,
        });
        self.play_state = PlayState::Loading;
        self.want = Some(id.clone());
        self.queued = None;
        self.gapless_want = None;
        match fallback {
            Fallback::AlternateLink => {
                self.info("Stream failed, getting a fresh link…");
                self.spawn_resolve(&id, ytdlp::resolve_fallback_stream);
            }
            Fallback::Download => {
                self.info("Stream failed again, downloading the song…");
                self.fetch_audio(&id);
            }
        }
        true
    }

    pub(super) fn record_play(&mut self) {
        let Some(track) = self.now_track().cloned() else {
            return;
        };
        self.history_data.record(&track);
        if let Err(e) = self.history_data.save() {
            self.error(format!("Could not save history: {e:#}"));
        }
        if let Some(s) = self.scrobbler.as_mut() {
            s.start(&track);
        }
    }

    pub(super) fn fetch_audio(&mut self, id: &str) {
        if self.fetching.as_deref() == Some(id) {
            return;
        }
        self.fetching = Some(id.to_string());
        let tx = self.tx.clone();
        let id = id.to_string();
        let audio = self.audio.clone();
        std::thread::spawn(move || {
            let result = ytdlp::fetch_audio(&id, &audio);
            let _ = tx.send(AppEvent::Audio { id, result });
        });
    }

    pub(super) fn load_track(&mut self, id: &str, duration: Option<u32>) {
        self.want = Some(id.to_string());
        self.queued = None;
        self.gapless_want = None;
        /* boot mpv while the stream URL resolves */
        let _ = self.ensure_player();
        let on_disk = if self.local.prefer_local || local::is_local_id(id) {
            local::path_for(id)
        } else {
            None
        };
        match on_disk.or_else(|| ytdlp::cached_audio(id)) {
            Some(path) => self.on_audio(id.to_string(), Ok(path)),
            None if local::is_local_id(id) => self.on_audio(
                id.to_string(),
                Err("This file is gone from your music folder (try :scan)".into()),
            ),
            None if self.audio.should_download(duration) => self.fetch_audio(id),
            None => self.resolve_stream(id),
        }
    }

    /* Start playing from the network right away; no full download first. */

    pub(super) fn resolve_stream(&mut self, id: &str) {
        self.spawn_resolve(id, ytdlp::resolve_stream);
    }

    fn spawn_resolve(
        &mut self,
        id: &str,
        resolve: fn(&str, &Audio) -> Result<ytdlp::Stream, String>,
    ) {
        if self.resolving.as_deref() == Some(id) {
            return;
        }
        self.resolving = Some(id.to_string());
        let tx = self.tx.clone();
        let id = id.to_string();
        let audio = self.audio.clone();
        std::thread::spawn(move || {
            let result = resolve(&id, &audio);
            let _ = tx.send(AppEvent::Stream { id, result });
        });
    }

    pub(super) fn on_stream(&mut self, id: String, result: Result<ytdlp::Stream, String>) {
        if self.resolving.as_deref() == Some(id.as_str()) {
            self.resolving = None;
        }
        if self.want.as_deref() != Some(id.as_str()) {
            if self.gapless_want.as_deref() == Some(id.as_str()) {
                self.gapless_want = None;
                if let Ok(stream) = result {
                    self.append_next(&id, |p| p.append_stream(&stream.url, stream.user_agent));
                }
            }
            return;
        }
        self.want = None;
        match result {
            Ok(stream) => {
                if let Err(e) =
                    self.load_faded(|p| p.load_with_agent(&stream.url, stream.user_agent))
                {
                    self.play_state = PlayState::Stopped;
                    self.error(format!("Playback failed: {e:#}"));
                }
            }
            Err(msg) => self.on_player(PlayerEvent::LoadError(msg)),
        }
    }

    pub(super) fn on_audio(&mut self, id: String, result: Result<std::path::PathBuf, String>) {
        if self.fetching.as_deref() == Some(id.as_str()) {
            self.fetching = None;
        }
        if self.want.as_deref() != Some(id.as_str()) {
            if self.gapless_want.as_deref() == Some(id.as_str()) {
                self.gapless_want = None;
                if let Ok(path) = result {
                    let path = path.to_string_lossy().into_owned();
                    self.append_next(&id, |p| p.append_file(&path));
                }
            }
            return;
        }
        self.want = None;
        match result {
            Ok(path) => {
                let path = path.to_string_lossy().into_owned();
                if let Err(e) = self.load_faded(|p| p.load(&path)) {
                    self.play_state = PlayState::Stopped;
                    self.error(format!("Playback failed: {e:#}"));
                }
            }
            Err(msg) => self.on_player(PlayerEvent::LoadError(msg)),
        }
    }

    pub(super) fn queue_next(&mut self) {
        self.queued = None;
        self.gapless_want = None;
        // mpv may still hold a song appended before the queue or mode changed.
        if let Some(p) = self.player.as_mut() {
            let _ = p.clear_upcoming();
        }
        if self.shuffle
            || self.on_radio
            || self.repeat == RepeatMode::One
            || self.sleep == Some(Sleep::AfterSong)
        {
            return;
        }
        let Some(next) = self.current.and_then(|c| self.queue.get(c + 1)) else {
            return;
        };
        let id = next.id.clone();
        let duration = next.duration;
        let on_disk = if self.local.prefer_local || local::is_local_id(&id) {
            local::path_for(&id)
        } else {
            None
        };
        match on_disk.or_else(|| ytdlp::cached_audio(&id)) {
            Some(path) => {
                let path = path.to_string_lossy().into_owned();
                self.append_next(&id, |p| p.append_file(&path));
            }
            None if local::is_local_id(&id) => {}
            None if self.audio.should_download(duration) => {
                if self.fetching.as_deref().is_none_or(|f| f == id) {
                    self.gapless_want = Some(id.clone());
                    self.fetch_audio(&id);
                }
            }
            None => {
                self.gapless_want = Some(id.clone());
                self.resolve_stream(&id);
            }
        }
    }

    /// Re-plans the following song when the queue or a playback mode changes
    /// after it was already appended to mpv or picked for a crossfade.
    pub(super) fn sync_upcoming(&mut self) {
        let next = self.current.and_then(|c| self.queue.get(c + 1));
        let upcoming = Upcoming {
            current: self.current,
            next: next.map(|t| t.id.clone()),
            len: self.queue.len(),
            shuffle: self.shuffle,
            repeat: Some(self.repeat),
            stop_after_song: self.sleep == Some(Sleep::AfterSong),
        };
        if self.upcoming == upcoming {
            return;
        }
        self.upcoming = upcoming;
        if matches!(self.play_state, PlayState::Playing | PlayState::Paused) && self.want.is_none() {
            self.xf_state = Next::Idle;
            self.queue_next();
        }
    }

    fn append_next(&mut self, id: &str, f: impl FnOnce(&mut Player) -> Result<bool>) {
        let Some(idx) = self.current.map(|c| c + 1) else {
            return;
        };
        if !matches!(self.play_state, PlayState::Playing | PlayState::Paused)
            || self.queue.get(idx).is_none_or(|t| t.id != id)
        {
            return;
        }
        let Some(player) = self.player.as_mut() else {
            return;
        };
        if f(player).unwrap_or(false) {
            self.queued = Some((idx, id.to_string()));
        }
    }

    fn enter_queued(&mut self) -> bool {
        let Some((idx, id)) = self.queued.take() else {
            return false;
        };
        if self.shuffle || self.repeat == RepeatMode::One || self.current != idx.checked_sub(1) {
            return false;
        }
        let Some(track) = self.queue.get(idx).filter(|t| t.id == id).cloned() else {
            return false;
        };
        self.resume = None;
        self.current = Some(idx);
        self.played.insert(idx);
        self.position = 0.0;
        self.duration = track.duration.map_or(0.0, f64::from);
        self.info(format!("♪ {}", track.label()));
        true
    }

    pub(super) fn prefetch_next(&mut self) {
        if self.shuffle || self.on_radio {
            return;
        }
        let Some(next) = self
            .current
            .and_then(|c| self.queue.get(c + 1))
            .cloned()
        else {
            return;
        };
        self.prefetch_track(&next);
    }

    /// Gets a song ready ahead of time: warms its stream URL, or downloads it.
    pub(super) fn prefetch_track(&mut self, next: &Track) {
        if self.fetching.is_some() {
            return;
        }
        let id = next.id.clone();
        if local::is_local_id(&id) || (self.local.prefer_local && local::path_for(&id).is_some()) {
            return;
        }
        if !self.audio.should_download(next.duration) {
            let audio = self.audio.clone();
            std::thread::spawn(move || ytdlp::warm_stream(&id, &audio));
            return;
        }
        if ytdlp::cached_audio(&id).is_none() {
            self.fetch_audio(&id);
        }
    }
}
