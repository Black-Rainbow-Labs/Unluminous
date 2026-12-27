//! The example's player, playing its clip from memory in a real window with the real engine.
//!
//! It checks two things a test with no window cannot. The page does what it is asked: play, pause, seek, volume, loop
//! and one frame at a time, and does not go to an address outside its own scheme. And after the clip has been played,
//! no file in the engine's folder holds any of the clip's bytes, which is looked for twice: while the engine is still
//! running and once it has gone.
//!
//! **The window is a second process**, this same program started with `--play`, because closing a window ends the
//! process it is in and nothing after `window::run` is reached. It writes what happened to a file as it closes, and
//! a run that wrote none has failed.
//!
//! The window opens behind whatever is in front and never takes the keyboard. A machine with no web view prints that
//! and passes, unless `UNLUMINOUS_REQUIRE_WEBVIEW=1`.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use unluminous_shell::window::{self, WindowOptions};
use unluminous_shell::{eframe, egui};
use unluminous_webview::player::{PlayerCommand, PlayerState};

#[allow(dead_code)]
#[path = "../examples/blank_window.rs"]
mod blank_window;

use blank_window::{Action, BlankWindow, BLANK, CLIP};

/// The longest the whole of it may take, on a machine that is busy.
const PATIENCE: Duration = Duration::from_secs(90);

/// One thing to ask of the player, and what its state has to become.
type Step = (&'static str, fn(&BlankWindow) -> Result<(), String>, fn(&PlayerState) -> bool);

/// Ask the example's player for something.
fn ask(window: &BlankWindow, command: PlayerCommand) -> Result<(), String> {
    window.player.as_ref().ok_or("there is no player")?.command(command)
}

/// Every step, in order. A step is asked for once the one before it has been seen.
const STEPS: [Step; 10] = [
    ("it plays by itself", |_| Ok(()), |now| now.playing && now.position > 0.4),
    ("it pauses", |window| ask(window, PlayerCommand::Pause), |now| !now.playing),
    (
        "it seeks",
        |window| ask(window, PlayerCommand::Seek(2.0)),
        |now| (now.position - 2.0).abs() < 0.001,
    ),
    (
        "one frame forward",
        |window| ask(window, PlayerCommand::Step(1)),
        |now| (now.position - 2.04).abs() < 0.001,
    ),
    (
        "two frames back",
        |window| ask(window, PlayerCommand::Step(-2)),
        |now| (now.position - 1.96).abs() < 0.001,
    ),
    (
        "the volume",
        |window| ask(window, PlayerCommand::Volume(0.25)),
        |now| (now.volume - 0.25).abs() < 0.001,
    ),
    ("it loops", |window| ask(window, PlayerCommand::Loop(true)), |now| now.looping),
    (
        "it stays on its own page when sent to the web",
        |window| {
            let player = window.player.as_ref().ok_or("there is no player")?;
            player.evaluate("location.href = 'https://example.com/'; player.loop(false)")
        },
        |now| !now.looping,
    ),
    (
        "and still answers afterwards",
        |window| ask(window, PlayerCommand::Seek(3.0)),
        |now| (now.position - 3.0).abs() < 0.001,
    ),
    (
        "it plays to the end",
        |window| ask(window, PlayerCommand::Play),
        |now| !now.playing && now.length > 3.9 && now.position >= now.length - 0.05,
    ),
];

/// What the run came to.
#[derive(Default)]
struct Outcome {
    done: Vec<String>,
    problem: Option<String>,
    /// Files holding the clip's bytes while the engine was running.
    held: Vec<String>,
    /// How many files were read while it was running.
    read: usize,
}

impl Outcome {
    /// Written by the window as it closes, one thing a line.
    fn write(&self, file: &Path) {
        let mut lines = vec![format!("read {}", self.read)];
        lines.extend(self.done.iter().map(|step| format!("done {step}")));
        lines.extend(self.held.iter().map(|path| format!("held {path}")));
        lines.extend(self.problem.iter().map(|problem| format!("problem {problem}")));
        std::fs::write(file, lines.join("\n")).expect("the outcome was written");
    }

    /// Read by the process that started the window.
    fn read(file: &Path) -> Self {
        let text = std::fs::read_to_string(file).expect("the window closed without an outcome");
        let mut outcome = Self::default();
        for line in text.lines() {
            match line.split_once(' ') {
                Some(("read", count)) => outcome.read = count.parse().unwrap(),
                Some(("done", step)) => outcome.done.push(step.to_owned()),
                Some(("held", path)) => outcome.held.push(path.to_owned()),
                Some(("problem", problem)) => outcome.problem = Some(problem.to_owned()),
                _ => panic!("an outcome holds no such line: {line}"),
            }
        }
        outcome
    }
}

/// The example, with the steps run in it.
struct Driven {
    window: BlankWindow,
    folder: PathBuf,
    outcome: Outcome,
    finished: bool,
    asked: bool,
    started: Instant,
}

impl Driven {
    /// Look at where the player is, and ask for the next step once the last has happened. True at the end.
    fn step(&mut self) -> bool {
        let player = self.window.player.as_ref().expect("the example opened its player");
        if let Some(problem) = player.problem() {
            self.outcome.problem = Some(problem.to_owned());
            return true;
        }
        let Some(state) = player.state() else { return self.out_of_time(None) };
        let (name, begin, reached) = STEPS[self.outcome.done.len()];
        if !self.asked {
            self.asked = true;
            self.outcome.problem =
                begin(&self.window).err().map(|problem| format!("{name}: {problem}"));
            return self.outcome.problem.is_some();
        }
        if reached(&state) {
            self.outcome.done.push(name.to_owned());
            self.asked = false;
            if self.outcome.done.len() == STEPS.len() {
                let (held, read) = files_holding_the_clip(&self.folder);
                self.outcome.held = held.iter().map(|path| path.display().to_string()).collect();
                self.outcome.read = read;
                return true;
            }
        }
        self.out_of_time(Some(state))
    }

    /// Whether to give up, with what was being waited for written down.
    fn out_of_time(&mut self, state: Option<PlayerState>) -> bool {
        let late = self.started.elapsed() > PATIENCE;
        if late {
            let step = STEPS[self.outcome.done.len()].0;
            self.outcome.problem =
                Some(format!("waited too long for \"{step}\"; it was at {state:?}"));
        }
        late
    }
}

impl eframe::App for Driven {
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        eframe::App::raw_input_hook(&mut self.window, ctx, raw_input);
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        eframe::App::ui(&mut self.window, ui, frame);
        if !self.finished && self.step() {
            self.finished = true;
            self.outcome.write(&self.folder.join("../outcome"));
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
        ui.ctx().request_repaint_after(Duration::from_millis(30));
    }
}

/// Pieces of the clip to look for: 32 bytes from every kilobyte of it. The first kilobytes of any MP4 file look alike,
/// and a repeated byte is in every file, so a piece with few different values in it is left out.
fn pieces() -> Vec<&'static [u8]> {
    let varied = |piece: &&[u8]| {
        let mut values = piece.to_vec();
        values.sort_unstable();
        values.dedup();
        values.len() > 16
    };
    CLIP.chunks_exact(1024).map(|kilobyte| &kilobyte[..32]).filter(varied).collect()
}

/// Every file under `folder` that holds a piece of the clip, and how many files were read.
fn files_holding_the_clip(folder: &Path) -> (Vec<PathBuf>, usize) {
    let wanted: std::collections::HashSet<&[u8]> = pieces().into_iter().collect();
    let starts: std::collections::HashSet<[u8; 4]> =
        wanted.iter().map(|piece| piece[..4].try_into().unwrap()).collect();
    let (mut found, mut read, mut folders) = (Vec::new(), 0, vec![folder.to_path_buf()]);
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                folders.push(path);
            } else if let Ok(bytes) = std::fs::read(&path) {
                read += 1;
                let holds = bytes.windows(32).any(|at| {
                    starts.contains(<&[u8; 4]>::try_from(&at[..4]).unwrap()) && wanted.contains(at)
                });
                if holds {
                    found.push(path);
                }
            }
        }
    }
    (found, read)
}

/// The search finds a piece of the clip in the middle of another file, or its finding nothing would mean nothing.
fn the_search_finds_what_is_there(scratch: &Path) {
    let folder = scratch.join("planted");
    std::fs::create_dir_all(&folder).unwrap();
    let mut other = vec![7u8; 5000];
    other.extend_from_slice(&CLIP[40_000..44_000]);
    other.extend_from_slice(&[9u8; 700]);
    std::fs::write(folder.join("cache"), other).unwrap();
    std::fs::write(folder.join("plain"), vec![0u8; 9000]).unwrap();
    assert_eq!(files_holding_the_clip(&folder), (vec![folder.join("cache")], 2));
}

/// Open the window, run every step and close it. Closing it ends this process.
fn play(folder: &Path) {
    let mut options = WindowOptions::new(folder.join("crash"));
    options.size = egui::vec2(900.0, 640.0);
    options.background = true;
    let web = folder.join("web");
    window::run(BLANK, options, move |cc| {
        let mut window = BlankWindow::new(&cc.egui_ctx, web.clone());
        window.run(Action::ShowThePlayer, &cc.egui_ctx);
        Box::new(Driven {
            window,
            folder: web,
            outcome: Outcome::default(),
            finished: false,
            asked: false,
            started: Instant::now(),
        })
    })
    .expect("the window opened and closed");
}

/// Start the window as a process of its own and wait for it to close.
fn play_in_another_process(folder: &Path) -> Outcome {
    let me = std::env::current_exe().expect("this program's own path");
    let mut child =
        std::process::Command::new(me).arg("--play").arg(folder).spawn().expect("started");
    let until = Instant::now() + PATIENCE + Duration::from_secs(30);
    while child.try_wait().expect("the window's process can be asked about").is_none() {
        if Instant::now() > until {
            let _ = child.kill();
            panic!("the window never closed");
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Outcome::read(&folder.join("outcome"))
}

/// The engine's own processes end a moment after its last view, and hold their files until then.
fn wait_for_the_engine_to_go(folder: &Path) {
    let lock = folder.join("EBWebView").join("lockfile");
    let until = Instant::now() + Duration::from_secs(20);
    while lock.exists() && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Delete the folder, waiting for a file the engine still holds after its lock has gone.
///
/// A folder that cannot be taken away has a file in it that could not be read either, so what is left is searched again
/// before every try. One that still cannot be taken away after twenty seconds fails the test.
/// @param scratch - the folder
/// @param web - the engine's folder in it
fn take_the_folder_away(scratch: &Path, web: &Path) {
    let until = Instant::now() + Duration::from_secs(20);
    while let Err(problem) = std::fs::remove_dir_all(scratch) {
        assert!(Instant::now() < until, "every file was free to be read: {problem}");
        std::thread::sleep(Duration::from_millis(100));
        let (left, _) = files_holding_the_clip(web);
        assert!(left.is_empty(), "the clip was left on the disk: {left:?}");
    }
}

fn main() {
    if !unluminous_webview::browser::SUPPORTED {
        println!("there is no web view on this platform, so nothing was played");
        return;
    }
    let arguments: Vec<String> = std::env::args().collect();
    if let [_, play_it, folder] = &arguments[..] {
        if play_it == "--play" {
            return play(Path::new(folder));
        }
    }
    let scratch = std::env::temp_dir().join(format!("blank-player-{}", std::process::id()));
    std::fs::create_dir_all(&scratch).unwrap();
    the_search_finds_what_is_there(&scratch);
    let outcome = play_in_another_process(&scratch);
    if let Some(problem) = &outcome.problem {
        let missing = problem.contains("could not start the browser");
        if missing && std::env::var_os("UNLUMINOUS_REQUIRE_WEBVIEW").is_none() {
            println!("nothing was played: {problem}");
            return;
        }
        panic!("after {:?}: {problem}", outcome.done);
    }
    assert_eq!(outcome.done.len(), STEPS.len(), "the window closed early: {:?}", outcome.done);
    let web = scratch.join("web");
    wait_for_the_engine_to_go(&web);
    let (after, read_after) = files_holding_the_clip(&web);
    println!(
        "{} steps; {} files read while playing, {read_after} after",
        STEPS.len(),
        outcome.read
    );
    assert!(read_after > 0, "the engine wrote its folder somewhere else");
    assert!(outcome.held.is_empty(), "on the disk while it played: {:?}", outcome.held);
    assert!(after.is_empty(), "the clip was left on the disk: {after:?}");
    take_the_folder_away(&scratch, &web);
}
