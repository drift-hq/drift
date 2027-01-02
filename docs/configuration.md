# Configuration

## Configuration

Settings live in `config.toml` inside Drift's config directory (`~/.config/drift/` on Linux). Drift never rewrites an existing `config.toml`, so your comments are safe. The only thing that writes it is the [first-run setup](usage.md#first-run), and only when there is no file yet. Restart Drift after editing.

```toml
[playback]
volume = 80
shuffle = false
repeat = "off"        # off, all or one
autoplay = false
restore_session = true
seek_step = 5.0
volume_step = 5.0

[crossfade]
enabled = false          # overlap the end of a song with the start of the next
duration = 6.0           # seconds of overlap when a song ends by itself, 0 to 30
skip_duration = 2.0      # seconds of overlap when you skip or pick a song, 0 = hard cut
start_fade = 0.0         # seconds to fade in when playback starts from a stop, 0 = off
curve = "equal-power"    # linear, equal-power, s-curve, quadratic or sqrt
# fade_in_curve = "s-curve"   # optional: a different curve for the incoming song
# fade_out_curve = "linear"   # optional: a different curve for the outgoing song
min_track = 30.0         # a song shorter than this many seconds does not crossfade into the next
gapless_albums = true    # songs that follow each other on one album play gaplessly

[artist]
popular_first = false # list an artist's most popular songs first, then more below

[ui]
accent = "cyan"       # a color name or a hex value like "#FF8800"
layout = 1            # 1 to 4, see Layouts (a custom layout in a theme is 5)
border = "plain"      # panel borders in layouts 2, 3 and 4: plain, rounded, double, thick or none
list_width = 70       # layout 2: percent of the width for the list, 40 to 85
lyrics_width = 40     # percent of the width for the L lyrics panel, 20 to 60
side_panel = true     # layout 2: the lyrics and cover column on the right
visualizer = true     # layouts 2, 3 and 4: the visualizer
status_bar = true     # layouts 2, 3 and 4: the bottom status bar

[theme]
main = ""             # starting theme from themes/, without .ron; empty uses theme.ron

[discord]
client_id = ""        # set this to enable Discord rich presence

[lastfm]
api_key = ""          # set both to enable Last.fm scrobbling, then run `drift --lastfm-login`
api_secret = ""

[listenbrainz]
token = ""            # set this to enable ListenBrainz scrobbling

[visualizer]
enabled = false       # drive the layout 2 visualizer with cava instead of the built-in animation
command = "cava"      # the cava executable
bars = 32             # how many bars cava computes, 1 to 256

[local]
enabled = true                 # scan the music folder and list it as a playlist
dir = ""                       # empty: use audio.download_dir
playlist = "Local Files"       # name of that playlist
recursive = true               # also look inside subfolders
prefer_local = true            # play songs found on disk from disk, even from search results
extensions = ["opus", "webm", "m4a", "mp3", "flac", "ogg", "wav", "aac", "mka"]

[audio]
download = false               # false: stream songs; true: download to the cache first
download_max_minutes = 15      # with download = true, longer songs are still streamed (0 = no limit)
download_dir = "~/Music/drift" # the directory where songs are saved
cookies_from_browser = ""      # e.g. "firefox" or "chrome"; passed to yt-dlp when YouTube blocks playback
stream_client = ""             # e.g. "android_vr", the YouTube client yt-dlp uses to stream songs
```

Accent color names are `black`, `red`, `green`, `yellow`, `blue`, `magenta`, `cyan`, `gray`, `dark-gray`, `light-red`, `light-green`, `light-yellow`, `light-blue`, `light-magenta`, `light-cyan` and `white`.

Keybinds go in a `[keys]` section, see [Custom keys](#custom-keys). If you already have a `config.toml` from an older version, add the `[audio]`, `[local]`, `[lastfm]` and `[listenbrainz]` sections by hand (a missing section just uses the defaults), since Drift never rewrites the file.

### Crossfade

Set `enabled = true` under `[crossfade]` to overlap the end of a song with the start of the next. mpv has no crossfade of its own, so Drift starts the next song in a second mpv at volume 0 and ramps the two volumes against each other. The second mpv only exists while two songs overlap.

- **`duration`** is the overlap, in seconds, when a song ends by itself. Drift starts the next song about 2.5 seconds earlier than that so it has loaded when the overlap begins. The overlap never takes more than half of the outgoing song. It works with shuffle, repeat and lists played from search results or history, and is skipped for repeat-one, for `:sleep song`, at the end of the list and for songs of unknown length.
- **`skip_duration`** is the overlap when you press next or previous, or pick another song while one is playing. `0` cuts straight to the new song. Skipping again during a fade carries on from where the volumes are.
- **`start_fade`** fades the volume in when playback starts from a stop, for example after the queue finished or after `:stop`. `0` turns it off.
- **`curve`** sets the shape of both fades. `equal-power` keeps the loudness steady for unrelated songs, `linear` keeps the summed amplitude steady and suits songs that are mixed to fit together, `s-curve` is gentle at both ends, `quadratic` starts slowly and `sqrt` starts fast. `fade_in_curve` and `fade_out_curve` override it for one side.
- **`min_track`** keeps short songs (intros, skits) from being faded out into the next one: a song shorter than this many seconds plays to its end.
- **`gapless_albums`** plays songs that follow each other on the same album gaplessly instead of crossfading, which keeps live and continuous albums intact. It needs the album name, which songs from search results and playlists carry.

Volume changes and pause work during a fade. Seeking affects the song that is fading in. Values outside their range are replaced by the defaults, with a message at startup.

### Streaming or downloading

By default Drift streams songs, so playback starts right away, even for hour-long tracks. It resolves streams with yt-dlp's `visionos` client, which is fast and needs no extra setup, caches the resolved URLs for 4 hours and resolves the next queued track while the current one plays. Set `stream_client` under `[audio]` to use a different client.

With `download = true` songs are cached on disk first, and the next song in the queue is fetched in the background while the current one plays. Songs longer than `download_max_minutes` are still streamed.

### Saving songs permanently

Set `download_dir` under `[audio]` in `config.toml` (default: `~/Music/drift`). The directory is created when needed. `~` expands to your home directory; relative paths resolve from the directory where you start Drift. Restart Drift after changing it.

- Press `D` to download the current song, including from fullscreen lyrics or cover art.
- Press `gd` to download the highlighted song without changing playback.
- Press `gD` to download all songs in the open album, playlist or queue. On the playlist list, it downloads the highlighted playlist. For search results and history, it downloads all currently loaded songs.
- In an album/playlist search picker, press `d` to download the entire collection. To download one song instead, press `Enter`, highlight the song, then press `gd`.
- The `G` context menu also offers `d` for one song and `D` for the whole list.
- Commands: `:download` (current song), `:download selected`, and `:download all`. `:dl` is an alias.

Downloads run in the background, one batch at a time, with progress and a completion summary. Duplicate songs within a batch are downloaded once, existing files are kept, and a failed song does not stop the rest. Keep Drift open until the batch finishes.

Files use the best available audio-only format in its original container, such as `.webm` or `.m4a`; no MP3 conversion or ffmpeg is required. Permanent downloads are separate from the playback cache: they work regardless of `audio.download` or `download_max_minutes`, use `cookies_from_browser` when configured, and are never automatically pruned.

### Local files

Drift can play the audio files in your music folder without the network. By default that is the directory your downloads go to (`audio.download_dir`, the one chosen during setup), so everything you download is playable offline right away. Set `dir` under `[local]` to use a different folder, for example `dir = "~/Music"`.

- **The playlist:** the folder shows up in the Playlists tab as `Local Files` (change the name with `playlist`), right after Liked Songs. It appears once the folder has at least one song. It works like any other playlist for playing, shuffling and queueing, but you can't rename, delete or edit it, because it always mirrors the folder.
- **When it updates:** the folder is scanned when Drift starts and after every download batch. Run `:scan` after adding or removing files by hand.
- **Downloaded songs** (`Artist - Title [id].ext`, the names Drift's own downloads use) keep their YouTube id. With `prefer_local = true` they play from disk wherever they appear (search results, the queue, other playlists, history), and Drift doesn't fetch them again. Set `prefer_local = false` to stream those and only play from disk through the local playlist.
- **Your own files** work too. Names like `Artist - Title.mp3` are split into artist and title; anything else uses the file name as the title and `Unknown` as the artist. They have no cover art, no Discord presence and nothing to download, but lyrics, scrobbling, likes, history and session restore work.
- **Which files count:** `extensions` (case-insensitive). Hidden files and folders are skipped, and `recursive = false` ignores subfolders.

### Themes

Themes restyle the whole interface. Put `.ron` theme files in a `themes/` folder
next to `config.toml` (see [Where Drift keeps its files](#where-drift-keeps-its-files))
and choose the one Drift starts with in `config.toml`:

```toml
[theme]
main = "mine"
```

`main` is the file name without `.ron`. Leave it empty to use `theme.ron`
directly in the config folder as the `default` theme. Without any theme files,
Drift keeps its built-in look.

`gt` and `gT` cycle through the themes, or use `:theme next`, `:theme prev` or
`:theme <name>`. New files in `themes/` appear in the cycle without a restart,
and the active theme is reread when you save its file, so you can tune colors
live. A broken theme file shows a message and keeps the last good look. Both
`next_theme` and `prev_theme` can be rebound under `[keys]`.

`drift --print-theme` prints a commented example based on the default layout,
ready to copy into `theme.ron` or `themes/` and edit into your own theme. The
first-run setup also writes it to `theme.ron` for you, unless you already have
one; uncomment and edit the parts you want to change.

Settings in a theme file are written in [RON](https://ron-rs.github.io/ron/) and
cover:

- **`colors`**: replaces the role colors used across the UI. `accent`, `text`,
  `subtext`, `muted`, `background`, `on_accent`, `highlight`, `warning`,
  `error`, `success` and `selection`. Each is a color name or `#RRGGBB`.
- **`border`**: `plain`, `rounded`, `double`, `thick` or `none`, overriding
  `[ui] border` for the session.
- **`glyphs`**: swaps any one-cell character for another everywhere on screen,
  for example `{"▎": "❯", "♥": "★"}` for the cursor bar and the liked heart.
- **`columns`**: replaces the track list columns with any order of `Marker`,
  `Number`, `Title`, `Artist`, `Album`, `Duration` and `Liked`, each with a
  `Length(cells)` or `Fill(weight)` width, an optional `label` and `color`.
- **`tabs`**: replacement names for the five tabs, in tab order.
- **`visualizer`**: `width` (1 to 20), `gap` (0 to 20) and `colors`, a list of
  colors from the bottom up.
- **`layout`**: a custom screen layout. `Rows` and `Columns` split space among
  children sized with `Length`, `Percent`, `Min` or `Fill`. Panes are `List`
  (exactly one), `Tabs`, `Player`, `NowPlaying`, `Cover`, `Record`, `Lyrics`,
  `Visualizer`, `Queue`, `Controls`, `Status`, `Progress`, `Text` (lines of
  segments that can use placeholders like `{title}`, `{artist}`, `{elapsed}`
  and `{liked}`), `Empty`, and wrappers `Frame(title, footer, align, line)`,
  `Style(colors, border)`, `Margin(x, y)`, `Pattern(glyph, fg)` and `PerTab`.

The example, also printed by `drift --print-theme` (uncomment what you want):

```ron
(
    // colors: (
    //     accent: "#c4a7e7",
    //     text: "#e0def4",
    //     subtext: "#908caa",
    //     muted: "#6e6a86",
    //     warning: "#f6c177",
    //     error: "#eb6f92",
    //     success: "#9ccfd8",
    // ),
    // border: plain,
    // layout: Rows([
    //     Length(1, Tabs),
    //     Fill(1, List),
    //     Length(4, NowPlaying),
    // ]),
)
```

A `layout` in a theme becomes layout 5 and is selected automatically when the
theme is picked; `:layout` still switches between it and the built-in layouts.
Switching to a theme without a layout returns to the layout from `config.toml`.
A theme that places a `Lyrics` pane starts with the lyrics panel open, and `L`
hides and shows it.

### Custom keys

To change keys, add a `[keys]` section to `config.toml`. Each line sets an action to one key or a list of keys and replaces that action's default keys. Everything you leave out keeps its default.

```toml
[keys]
quit = "ctrl+q"
move_down = ["j", "down", "ctrl+n"]
move_up = ["k", "up", "ctrl+p"]
go_top = ["gg", "home"]
shuffle = []                  # an empty list unbinds the action
```

A key is a character (`"x"`, `"G"`, `"/"`), a name (`space`, `enter`, `esc`, `tab`, `backtab`, `backspace`, `delete`, `insert`, `home`, `end`, `pageup`, `pagedown`, `up`, `down`, `left`, `right`, `menu`, `f1` to `f12`), `ctrl+` plus a key, or a sequence like `"gg"` or `"ctrl+x g"`. Counts (`5j`) keep working on any binding. If you bind a key that is a default of another action, the other action loses it. A mistake in `[keys]` shows a message at startup and falls back to the default keys.

| Action | Default keys |
| --- | --- |
| `move_down` `move_up` | `j` `down` / `k` `up` |
| `half_page_down` `half_page_up` | `ctrl+d` / `ctrl+u` |
| `page_down` `page_up` | `ctrl+f` `pagedown` / `ctrl+b` `pageup` |
| `go_top` `go_bottom` | `gg` `home` / `ge` `end` |
| `next_view` `prev_view` | `tab` / `backtab` |
| `view_results` `view_queue` `view_playlists` | `gr` / `gq` / `gp` |
| `view_recent` `view_most_played` | `gh` / `gm` |
| `toggle_queue_sidebar` | `Q` |
| `activate` | `enter` |
| `pause` | `space` |
| `next` `prev` | `n` `>` / `N` `<` |
| `seek_back` `seek_forward` | `h` `left` / `l` `right` |
| `volume_up` `volume_down` | `+` `=` / `-` `_` |
| `add` `add_all` `play_all` | `a` / `A` / `P` |
| `delete` | `x` `delete` `dd` |
| `move_item_down` `move_item_up` | `J` / `K` |
| `shuffle` `repeat` | `s` / `r` |
| `like` | `f` |
| `menu` | `G` `menu` |
| `go_artist` `go_similar` `go_album` `save_album` | `ga` / `gs` / `gb` / `gB` |
| `download` `download_selected` `download_all` | `D` / `gd` / `gD` |
| `lyrics_panel` `lyrics` | `L` / `F` |
| `toggle_layout` | `ctrl+l` |
| `next_theme` `prev_theme` | `gt` / `gT` |
| `search` `command` | `/` / `:` |
| `help` | `?` |
| `quit` | `q` |
| `back` | `backspace` `esc` |

In the Playlists tab `seek_forward` opens the selected playlist, and `seek_back` or `back` leaves it. Only the main view is remappable. Popups, the command line and fullscreen lyrics keep their own keys, and the in-app help (`?`) still lists the defaults.

### Environment variables

| Variable | What it does |
| --- | --- |
| `DRIFT_CONFIG_DIR` | where Drift keeps `config.toml`, your playlists and the Last.fm session |
| `DRIFT_STATE_DIR` | where Drift keeps the saved session, history and scrobble queues |
| `DRIFT_MPV_ARGS` | extra arguments passed to mpv |

## Where Drift keeps its files

On Linux the directories below are the defaults. On macOS and Windows Drift uses the platform's own config, cache and local data folders instead. Settings from the older `ytm-tui` folder are moved over automatically.

| What | File | Directory |
| --- | --- | --- |
| Settings | `config.toml` | config (`~/.config/drift/`) |
| Themes | `theme.ron`, `themes/*.ron` | config |
| Playlists and likes | `playlists.json` | config |
| Last.fm session | `lastfm.json` | config |
| Saved session | `session.json` | state (`~/.local/state/drift/`) |
| Listening history | `history.json` | state |
| Undelivered scrobbles | `lastfm_queue.json`, `listenbrainz_queue.json` | state |
| Playback cache | `audio/` | cache (`~/.cache/drift/`) |
| Downloads | your songs | `audio.download_dir` (`~/Music/drift`) |

Back up `playlists.json` and `history.json` if you want to keep your library and play counts. Everything else can be recreated.
