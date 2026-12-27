# unluminous-webview

Web pages and media inside an egui window, drawn by WebView2 on Windows and WKWebView on macOS. Unluminous's browser tabs,
the Designer's pages and the Realm's browser and video nodes are built on it, and so is any other application's player.

It is built on `unluminous-shell`, and is depended on from another workspace the same way, by git revision. That crate's
README says how, and what has to be patched.

## A player of media held in memory

`player_view::PlayerView` is the whole of one. `crates/unluminous-shell/examples/blank_window.rs` uses it.

```rust
let media = MediaServer::new("irr");
media.serve("clip-1", MediaSource::in_memory(bytes, "video/mp4"), PlayerOptions::default())?;
let mut player = PlayerView::new(media.clone(), web_folder);
player.open("clip-1");
```

Three calls a frame, in this order:

| Call | From |
|---|---|
| `player.before_the_frame(ctx)` | `eframe::App::raw_input_hook`. A view is made here, because making one waits in a message pump that a frame must not be inside |
| `player.show(area)` | Where the player goes. A frame without this call hides it |
| `player.after_the_frame(ctx, frame)` | The end of `eframe::App::ui` |

`player.command(PlayerCommand::Seek(2.0))` asks for something, and `player.state()` answers the position, the length, and
whether it is playing, from what the page writes in its title. The page cannot call the application.

`MediaSource::new(length, mime, open)` serves anything that is `Read + Seek`. `open` is called once a request. A read that
fails is answered 500 with no bytes at all, so an encrypted reader whose chunk does not verify never has part of it shown.
`MediaServer::forget_everything` stops serving, and the next request is answered 404.

**What a player may reach and keep** is `WebOptions::media`:

- A page may be navigated to its own scheme and to nothing else.
- WebView2 is started with every name lookup refused, and the page's `Content-Security-Policy` allows media from its own
  scheme only.
- The engine's profile is in memory. What it writes besides goes under the folder given to `PlayerView::new`, which is
  WebView2's user data folder. A view is refused while no folder has been named, because the engine would otherwise keep
  its files beside the program.
- Every answer carries `Cache-Control: no-store`.

`crates/unluminous-shell/tests/player_live.rs` plays a clip in a real window and then reads every file in that folder,
looking for the clip's bytes. The engine's processes hold decoded media in their own memory, which the page file can hold;
nothing here changes that.

## A browser

`browser::BrowserHost` places the native views of any number of tabs, and `browser::BrowserTab` is a tab with a history.
What an application's settings say is read through `settings::WebSettings`, and what the host needs to know about a tab
through `browser::WebTab`. `browser_view` draws the address bar.

A local HTML file is served under the application's own scheme, which is its `Product::id`, from the folder the tab was
opened in and nowhere above it.

An application's own protocol is `media::Protocol`, given in `WebOptions::protocols` with its scheme.
