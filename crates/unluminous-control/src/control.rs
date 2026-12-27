//! The channel a running Unluminous is driven down.
//!
//! A thread listens on `127.0.0.1` on a port the operating system chose, reads one JSON object a
//! line, and puts what it read on a queue for the window to answer on its next frame. That is the
//! whole mechanism; what the commands *mean* is `app::cli`, and what they are *called* is
//! `unluminous_cli::catalogue`, which both halves share so they cannot drift apart.
//!
//! ## Why a socket on the loopback interface
//!
//! It is the only transport that is one piece of code on both platforms. A Unix domain socket is
//! the obvious answer on macOS and the standard library has no portable way to open one on Windows,
//! where the equivalent is a named pipe with a different API and different semantics — two
//! implementations, two sets of bugs, and a dependency to paper over them. A loopback socket is
//! `std::net` on both, and it has a second advantage that matters for what `task-1661` is for: any
//! language with a socket and a JSON library can drive Unluminous in three lines, so `unluminous-cli` is the
//! comfortable way in rather than the only one.
//!
//! What it costs is that every program running as this person can reach the port, which a socket
//! with file permissions would not allow. That is what the token answers: it is written into the
//! instance file, which lives in the person's own settings folder, and a request without it is
//! refused. It does not defend against another program running as them — nothing on a desktop does
//! — but it does stop a page in a browser, which can post to a loopback port and cannot read a
//! file, from driving somebody's editor.
//!
//! Nothing is ever bound to anything but `127.0.0.1`. There is a test for it.
//!
//! ## Why the window answers rather than the thread
//!
//! Every command changes or reads the window's own state, and the window is a single thread with a
//! frame loop. So the listener does not touch it: it queues the request, wakes the window, and
//! waits for the answer. The window drains the queue at the top of a frame, which is also what
//! makes a command's effect visible in the very next screenshot.
//!
//! Some answers cannot be given on the frame they were asked on — a screenshot arrives a frame
//! later, a search is still running, git is on its own thread — so a [`Pending`] can be held and
//! answered whenever it is ready. That is why it carries its own channel rather than being answered
//! by returning a value.
//!
//! ## Why the wake repeats
//!
//! `task-1691` measured a window that answered nothing for sixty-five seconds while sleeping at no
//! processor use, still listening, with four connection threads parked on their deadlines and the
//! frame loop parked in its ordinary event wait. The queue was full and nothing drained it.
//!
//! The wake was one call to `egui::Context::request_repaint`, and one repaint request is not a
//! reliable way to wake a window. Two mechanisms lose it, both in code Unluminous does not own.
//! `ContextImpl::request_repaint_after` calls the backend's callback only `if delay <
//! viewport.repaint.repaint_delay`, so a request made while the window is already repainting sends
//! nothing at all; and `eframe`'s `user_event` throws away a request whose pass number is more than
//! one behind the current one — "Got outdated UserEvent::RequestRepaint" — on the assumption that
//! the repaint it asked for has already happened. That assumption is right for a repaint and wrong
//! for a wake: the work is still on the queue and the wake is gone.
//!
//! So the wake repeats. While a request is still on the queue the window is woken again every
//! [`NUDGE`], and the moment the window picks the request up the nudging stops — which is the
//! ticket's "set the control flow to `Poll` while a request is outstanding" reached from outside
//! the event loop, where Unluminous sits. `app::cli::pump_control` already does the same thing one step
//! later, for a request the window is holding.

use std::io::{BufRead, BufReader, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::catalogue::SLACK_MS;
use crate::instances::{self, Instance};
use crate::program::Channel;
use crate::protocol::{code, Failure, Reply, Request};
use crate::Program;

thread_local! {
    /// How a child started by the code running now reaches the project tab that started it. See
    /// [`running_for`].
    static RUNNING_FOR: std::cell::RefCell<Option<(String, u32)>> = const { std::cell::RefCell::new(None) };
}

/// Say which project tab's code is about to run on this thread, until the answer is dropped (`task-2322`).
///
/// **A window holds a project a tab, and every tab is one process**, so the process id that
/// `UNLUMINOUS_INSTANCE` carried names every tab of the window at once. An agent started by Agent Chat in a
/// tab that is not showing, told the process id, would drive the tab that is. So `ProjectWindow` names the
/// tab it is about to run, by its command channel's port, before it runs any of that tab's code, and
/// [`this_tab`] is what `agent_tasks::how_to_reach_this_window` reads. Every child a tab starts is started
/// from that tab's own turn on the window's thread, which is what makes a thread local the right place.
///
/// `tab` is the tab's number in its window, which the Agent Tasks board writes into a claim so that two tabs
/// sharing one board and one process can tell whose agent a card is (`agent_tasks::owner`).
pub fn running_for(address: Option<String>, tab: u32) -> RunningFor {
    let before = RUNNING_FOR.with(|cell| cell.replace(address.map(|address| (address, tab))));
    RunningFor { before }
}

/// What [`running_for`] answers: the tab named until it is dropped, and the one named before it after.
pub struct RunningFor {
    before: Option<(String, u32)>,
}

impl Drop for RunningFor {
    fn drop(&mut self) {
        let before = self.before.take();
        RUNNING_FOR.with(|cell| *cell.borrow_mut() = before);
    }
}

/// How a child of the code running now names its window to `unluminous-cli`: the tab's port when a
/// `ProjectWindow` said which tab this is, and the process id otherwise, which is what it always was.
pub fn this_tab() -> String {
    RUNNING_FOR
        .with(|cell| cell.borrow().as_ref().map(|(address, _)| address.clone()))
        .unwrap_or_else(|| std::process::id().to_string())
}

/// The project tabs of this window that are open. Empty until a `ProjectWindow` says, and then the first tab
/// is the only one there is.
static OPEN_TABS: std::sync::Mutex<Vec<u32>> = std::sync::Mutex::new(Vec::new());

/// Record which project tabs of this window are open. `ProjectWindow` calls it whenever a tab opens or closes.
pub fn set_open_tabs(tabs: &[u32]) {
    if let Ok(mut open) = OPEN_TABS.lock() {
        *open = tabs.to_vec();
    }
}

/// Whether project tab `tab` of this window is open.
pub fn tab_is_open(tab: u32) -> bool {
    OPEN_TABS
        .lock()
        .map(|open| match open.is_empty() {
            true => tab == 0,
            false => open.contains(&tab),
        })
        .unwrap_or(tab == 0)
}

/// The number of the project tab whose code is running now: 0 for a window's first tab, and for any code a
/// `ProjectWindow` did not start.
pub fn this_tab_number() -> u32 {
    RUNNING_FOR.with(|cell| cell.borrow().as_ref().map(|(_, tab)| *tab).unwrap_or(0))
}

/// How long the listener will hold a connection open waiting for the window to answer.
///
/// Longer than any command's own wait, because the command's own timeout is the one that should
/// fire and say what it was waiting for. This is the backstop for a window that has stopped drawing
/// altogether, and for a client too old to say how long it will wait.
///
/// **Derived rather than written down** (`task-1984` L2). It was 120 seconds with that same sentence
/// above it while `catalogue::BUILD_WAIT_MS` was five times longer, so `debug start
/// --wait-for-pause` on a cold cargo build answered `timed-out` after two minutes while the window
/// was still correctly waiting, and the answer went to a connection nobody was reading.
/// `terminal read --wait-for … --timeout 300000` was cut at 120 the same way.
/// `the_backstop_outlasts_every_command_that_waits` is what keeps the sentence true.
pub fn backstop(program: &Program) -> Duration {
    Duration::from_millis(program.catalogue.longest_wait_ms + SLACK_MS)
}

/// How often the window is woken again while a request is still on the queue.
///
/// Twenty times a second. A window that is drawing discards a repaint request for nothing, and a
/// window that is not drawing needs one of them to get through — see the module comment. It stops
/// the moment the request is picked up, so the ordinary case costs one extra wake at most.
pub const NUDGE: Duration = Duration::from_millis(50);

/// How long a request waits with no frame drawn before the wake stops being a repaint request.
///
/// `NUDGE` on its own was measured failing. A window on macOS held four requests for three hundred
/// and fifty-nine seconds without drawing, which is seven thousand repaint requests asked for and
/// lost, and `app::HEARTBEAT` did not recover it either — a repaint asked for after a delay is a
/// timer the run loop fires from inside itself, and a run loop that is not running fires nothing.
/// Activating the window recovered it every time, so what gets through is an event on the main run
/// loop rather than another repaint request. [`Options::wake_harder`] is what puts one there.
///
/// Half a second, which is `app::HEARTBEAT`: by then a window that is merely busy has drawn, so
/// anything still silent is not drawing. It costs one post to the main queue every [`NUDGE`] for as
/// long as that is true, and nothing at all in the ordinary case.
const ESCALATE: Duration = Duration::from_millis(500);

/// The largest amount taken off the caller's own deadline so that the window's refusal beats the
/// client's socket timeout.
///
/// The two say different things. The client's says only that nothing came back; the window's says
/// how long it has been since a frame was drawn and how many requests are queued, which is the
/// difference between "it is busy" and "it has stopped".
///
/// A **share** of the deadline rather than a fixed amount, because both ends of the range matter: a
/// tenth of a second off a fifteen-second wait is inside the granularity of the nudge loop and the
/// client wins the race, and half a second off a five-hundred-millisecond wait would answer before
/// the window had a chance to. See [`margin_for`].
const MARGIN: Duration = Duration::from_millis(500);

/// How much of the caller's deadline to keep back: a tenth of it, and never more than [`MARGIN`].
fn margin_for(deadline: Duration) -> Duration {
    (deadline / 10).min(MARGIN)
}

/// A frame drawn within this is a window that is plainly still drawing.
const STOPPED: Duration = Duration::from_secs(1);

/// One request, waiting for the window to answer it.
///
/// Dropping it without answering sends a failure rather than nothing, so a caller is never left
/// waiting because an arm of a match forgot to reply.
pub struct Pending {
    pub request: Request,
    reply: Option<Sender<Reply>>,
    /// Set by [`Server::take`], so the connection thread knows to stop waking the window.
    taken: Arc<AtomicBool>,
    /// Set by the connection thread when the caller's deadline passed with this still on the
    /// queue. The window throws such a request away instead of running it.
    abandoned: Arc<AtomicBool>,
    /// When it went on the queue, and how long the caller was prepared to wait from then.
    ///
    /// The flag above is the connection thread *reporting* that the caller has gone; these two let
    /// the window **derive** it, which is the rule `follow_the_open_file` and the relayout
    /// fingerprint already keep. It is not belt and braces: a process whose threads all stop
    /// together — suspended, swapped out, a machine that slept — comes back with the queue full and
    /// nobody having had a chance to set anything, and the frame loop can reach the request before
    /// the connection thread reaches its own deadline. Measured on Windows with the whole process
    /// suspended: the flag alone let `run add` be applied a second after the caller had been told
    /// it timed out.
    queued_at: Instant,
    patience: Duration,
}

impl Pending {
    /// Answer it. There is one answer and then the connection closes.
    pub fn answer(mut self, reply: Reply) {
        if let Some(channel) = self.reply.take() {
            let _ = channel.send(reply);
        }
    }

    /// A request from a test, answered down the channel this returns, exactly as a connection's is.
    ///
    /// `task-2364`. A window test drove a command with `run_command_line` and needed the answer on the
    /// frame it was asked, so a command that holds its answer until a thread replies, such as
    /// `editor signature --wait`, failed whenever the thread was slower than the frame. A request made
    /// here goes into `cli_waiting` like one from `unluminous-cli`, and the frames the test draws answer
    /// it when it is ready or when its own deadline passes.
    pub fn for_a_test(request: Request) -> (Self, std::sync::mpsc::Receiver<Reply>) {
        let (sender, receiver) = std::sync::mpsc::channel();
        let pending = Pending {
            request,
            reply: Some(sender),
            taken: Arc::new(AtomicBool::new(true)),
            abandoned: Arc::new(AtomicBool::new(false)),
            queued_at: Instant::now(),
            patience: Duration::from_secs(24 * 60 * 60),
        };
        (pending, receiver)
    }

    /// The command's wire name, such as `tab.open`.
    pub fn command(&self) -> &str {
        &self.request.command
    }

    /// True when the caller gave up before the window ever picked this up.
    ///
    /// It has already been told the command did not happen, so running it now would make that a
    /// lie — which is what `task-1691` measured three times over: `run add`, `run remove` and `run
    /// rerun` each reported a timeout and each had been applied.
    ///
    /// Asked at the moment the window is about to run the command, so the deadline it compares
    /// against is only ever the one for a request that sat on the queue too long. A command the
    /// window took at once and is *holding* — `terminal read --wait-for`, a git action — was not
    /// abandoned however long it goes on to wait, because it is past this point already.
    pub fn was_abandoned(&self) -> bool {
        self.abandoned.load(Ordering::SeqCst) || self.queued_at.elapsed() > self.patience
    }
}

impl Drop for Pending {
    fn drop(&mut self) {
        if let Some(channel) = self.reply.take() {
            let _ = channel.send(Reply::failed(
                "",
                code::FAILED,
                "The window dropped the request without answering it.",
            ));
        }
    }
}

/// What the listener knows about the window without asking it anything.
///
/// Three numbers, and between them they say whether a window that has not answered is busy or has
/// stopped — which is what a caller that times out actually needs to be told, and what
/// `task-1691`'s agent had to run `sample` on the process to find out.
struct Health {
    /// When the channel opened, which every other measurement here is against.
    started: Instant,
    /// Frames the window has drawn since then.
    frames: AtomicU64,
    /// Milliseconds since [`Self::started`] at the top of the last frame, or zero for none yet.
    last_frame_ms: AtomicU64,
    /// Requests queued and not yet picked up by the window.
    queued: AtomicUsize,
}

impl Health {
    fn new() -> Self {
        Self {
            started: Instant::now(),
            frames: AtomicU64::new(0),
            last_frame_ms: AtomicU64::new(0),
            queued: AtomicUsize::new(0),
        }
    }

    /// Note that a frame has begun. [`Server::take`] is the only caller, because it is called once
    /// at the top of every frame and by nothing else — so counting frames needs no new call site
    /// and no rule anybody has to remember.
    fn a_frame_began(&self) {
        self.frames.fetch_add(1, Ordering::Relaxed);
        let since = self.started.elapsed().as_millis().min(u64::MAX as u128) as u64;
        self.last_frame_ms.store(since.max(1), Ordering::Relaxed);
    }

    /// How long ago the last frame was, or nothing when there has never been one.
    fn since_the_last_frame(&self) -> Option<Duration> {
        let last = self.last_frame_ms.load(Ordering::Relaxed);
        if last == 0 {
            return None;
        }
        Some(self.started.elapsed().saturating_sub(Duration::from_millis(last)))
    }

    /// The sentence a timeout carries, said in what is actually known rather than in guesses.
    fn what_was_seen(&self) -> String {
        let queued = self.queued.load(Ordering::Relaxed);
        let waiting = match queued {
            1 => "1 request is queued".to_owned(),
            several => format!("{several} requests are queued"),
        };
        match self.since_the_last_frame() {
            None => format!(
                "It has drawn no frame at all since the command channel opened, and {waiting}."
            ),
            Some(since) if since < STOPPED => {
                format!("It drew a frame {} ago and {waiting}, so it is busy rather than stopped.", spell(since))
            }
            Some(since) => format!(
                "It has not drawn a frame for {} and {waiting}, so it is not drawing rather than busy.",
                spell(since)
            ),
        }
    }
}

/// A duration in the units a person reads it in.
fn spell(how_long: Duration) -> String {
    let millis = how_long.as_millis();
    if millis < 1_000 {
        format!("{millis} ms")
    } else {
        format!("{:.1} s", how_long.as_secs_f64())
    }
}

/// Something that wakes the window. Called from a connection's own thread.
pub type Wake = Arc<dyn Fn() + Send + Sync>;

/// A host's answer to whether a request may be run now: `None` to let it through, or why not.
///
/// Called on the thread that calls [`Server::take`], which is the window's, so it can read the window's own state.
pub type Refuse = Rc<dyn Fn(&Request) -> Option<Failure>>;

/// What a host wants of its channel. [`Options::new`] has every default.
pub struct Options {
    pub program: &'static Program,
    /// The folder or document this window is showing, which is one of the ways a client names it.
    pub folder: PathBuf,
    /// Which tab of its window this is: 0 for a window with one, and for the first tab of one with several.
    pub tab: u32,
    /// Whether to open the channel at all. True to begin with only when the program's channel is
    /// [`Channel::Open`]; a host whose channel starts closed sets it once the person has asked for it.
    pub enabled: bool,
    /// Asks for a frame. A request is answered at the top of one.
    pub wake: Wake,
    /// Asks for a frame another way, once a request has waited half a second with none drawn. The same as `wake`
    /// unless the host has a way that gets through to a run loop that has stopped reading repaint requests.
    pub wake_harder: Wake,
    /// Told the wire name of each request as it arrives, for a harness that measures how long an answer took.
    pub arrived: Option<fn(&str)>,
    /// Asked about every request before the host is given it. See [`Refuse`].
    pub refuse: Option<Refuse>,
}

impl Options {
    /// The channel of a window with one tab, open or closed as the program says.
    /// @param program - whose channel it is
    /// @param folder - what the window is showing
    /// @param wake - asks the window for a frame
    pub fn new(program: &'static Program, folder: PathBuf, wake: Wake) -> Self {
        Self {
            program,
            folder,
            tab: 0,
            enabled: program.channel == Channel::Open,
            wake_harder: wake.clone(),
            wake,
            arrived: None,
            refuse: None,
        }
    }
}

/// The listening thread, and the file that says how to reach it.
pub struct Server {
    program: &'static Program,
    refuse: Option<Refuse>,
    /// Told when the channel closes, so the listening thread lets go of the port.
    closing: Arc<AtomicBool>,
    instance: Instance,
    requests: Receiver<Pending>,
    /// Where the instance file was written, so the same one is removed when Unluminous stops.
    file: PathBuf,
    health: Arc<Health>,
}

impl Server {
    /// Open the channel and advertise it, or do nothing when the host has not enabled one that starts closed.
    ///
    /// A closed channel is one that does not exist: nothing listens, there is no instance file and no token is
    /// made. Failing to open one is reported and also answers `None`, because a window that cannot open a port is
    /// still a window and refusing to start would be the wrong trade.
    /// @param options - whose channel it is and what the host wants of it
    pub fn open(options: Options) -> Option<Self> {
        if !options.enabled {
            return None;
        }
        let name = options.program.name;
        match Self::listen(options) {
            Ok(server) => Some(server),
            Err(problem) => {
                eprintln!("{name} could not open its command channel: {problem}");
                None
            }
        }
    }

    /// Bind a port, start the listening thread, and then write down how to reach it. The file comes last, so a
    /// client that finds it finds somebody listening.
    fn listen(options: Options) -> std::io::Result<Self> {
        let Options { program, folder, tab, wake, wake_harder, arrived, refuse, .. } = options;
        let listener = bind()?;
        let port = listener.local_addr()?.port();
        let instance = Instance {
            pid: std::process::id(),
            port,
            token: token()?,
            folder,
            started: instances::now(),
            tab,
            showing: true,
        };
        let (sender, requests) = mpsc::channel();
        let health = Arc::new(Health::new());
        let closing = Arc::new(AtomicBool::new(false));
        let line = Line {
            program,
            sender,
            expected: instance.token.clone(),
            wake,
            wake_harder,
            arrived,
            health: health.clone(),
        };
        let told = closing.clone();
        std::thread::Builder::new()
            .name(format!("{}-control", program.id))
            .spawn(move || accept(listener, line, told))?;
        let mut server =
            Server { program, refuse, closing, instance, requests, file: PathBuf::new(), health };
        // Dropping the server on a failure here closes the port again.
        server.file = instances::advertise(program, &server.instance)?;
        Ok(server)
    }

    /// The refusal the host gives this request, if it gives one.
    ///
    /// [`Server::take`] asks for every request before handing it over. A host that **holds** a command and answers
    /// it on a later frame asks again before it answers, because what it is allowed to say may have changed while
    /// it waited: a vault can be locked between the frame a search was asked for and the frame it finished.
    /// @param request - what was asked
    pub fn refusal(&self, request: &Request) -> Option<Reply> {
        let failure = self.refuse.as_ref()?(request)?;
        Some(Reply::failed(&request.command, &failure.code, failure.message))
    }

    /// Which port this Unluminous is listening on, for a test and for the status command.
    pub fn port(&self) -> u16 {
        self.instance.port
    }

    /// The token a request has to carry, for a test.
    pub fn token(&self) -> &str {
        &self.instance.token
    }

    /// Say in the instance file whether the window is showing this project tab, which is how a process id that
    /// names every tab of a window is read as the one on the screen (`task-2322`). Writes only when it moved.
    pub fn set_showing(&mut self, showing: bool) {
        if self.instance.showing == showing {
            return;
        }
        self.instance.showing = showing;
        if let Err(problem) = instances::advertise(self.program, &self.instance) {
            eprintln!("{} could not write its instance file: {problem}", self.program.name);
        }
    }

    /// What this channel advertises in its instance file.
    pub fn instance(&self) -> &Instance {
        &self.instance
    }

    /// Everything that has arrived and not been answered yet.
    ///
    /// Called once at the top of a frame. It never blocks: a frame that finds nothing waiting is
    /// the ordinary case, and the window has drawing to do.
    ///
    /// It is also where a frame is counted, because it is the one thing the window does once at the
    /// top of every frame and nowhere else. Each request is marked as taken on the way out, which
    /// is what stops the connection thread waking the window about it again.
    pub fn take(&self) -> Vec<Pending> {
        self.health.a_frame_began();
        let mut out = Vec::new();
        while let Ok(pending) = self.requests.try_recv() {
            pending.taken.store(true, Ordering::SeqCst);
            self.health.queued.fetch_sub(1, Ordering::SeqCst);
            // Before the host sees it, so no command it goes on to run can be one it had to refuse.
            match self.refusal(&pending.request) {
                Some(refusal) => pending.answer(refusal),
                None => out.push(pending),
            }
        }
        out
    }
}

impl Drop for Server {
    /// Stop advertising, and let go of the port.
    ///
    /// The file goes first, so nobody is told about a channel that is closing. The listening thread is asleep in
    /// `accept`, so it is told to stop and then woken by one connection; the port is free once it has gone. A
    /// command a connection is still holding is left to finish.
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.file);
        self.closing.store(true, Ordering::SeqCst);
        let address = SocketAddr::from((Ipv4Addr::LOCALHOST, self.instance.port));
        let _ = TcpStream::connect_timeout(&address, Duration::from_millis(200));
    }
}

/// Open the listener.
///
/// Loopback only, and port zero so the operating system finds a free one. Several Unluminous windows run at
/// once, so a fixed port would be a fixed collision. Split out from [`Server::start`] so that a
/// test can assert on the address it binds without starting a thread: a command channel reachable
/// from the network would be a text editor anybody could type into, and that is the one thing here
/// that must never quietly change.
fn bind() -> std::io::Result<TcpListener> {
    TcpListener::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, 0)))
}

/// What every connection needs, one copy each.
#[derive(Clone)]
struct Line {
    program: &'static Program,
    sender: Sender<Pending>,
    /// The token a request has to carry.
    expected: String,
    wake: Wake,
    wake_harder: Wake,
    arrived: Option<fn(&str)>,
    health: Arc<Health>,
}

/// Take connections until the channel is closed.
fn accept(listener: TcpListener, line: Line, closing: Arc<AtomicBool>) {
    for stream in listener.incoming() {
        if closing.load(Ordering::SeqCst) {
            return;
        }
        let Ok(stream) = stream else {
            continue;
        };
        let theirs = line.clone();
        // A thread each, because a command may be asked to wait — `terminal read --wait-for` holds
        // on until the shell has finished — and one connection waiting must not stop the next one
        // being read.
        let _ = std::thread::Builder::new()
            .name(format!("{}-control-connection", line.program.id))
            .spawn(move || serve(stream, &theirs));
    }
}

/// One connection: read a request, have it answered, write the answer.
fn serve(stream: TcpStream, on: &Line) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(10)));
    // One handle for the whole conversation, read through a `BufReader` and then taken back out to
    // write the answer through. It used to read through a `BufReader` built from the stream and
    // write through a `try_clone` of it, which closed the reading handle the moment the request had
    // been read — while the caller was still waiting for the answer. That is what
    // `a_request_reaches_the_window_and_the_answer_comes_back` failed on, about one run in five of
    // the whole library suite: the reply was written and flushed successfully and the caller's read
    // came back `ConnectionReset` with nothing in it, which is what Windows does when a socket is
    // torn down with anything still owing on it. One handle, closed once, after the answer has
    // gone.
    let mut reading = BufReader::new(stream);
    let mut line = String::new();
    if reading.read_line(&mut line).is_err() {
        return;
    }
    // Taken back out before the request is queued rather than after it is answered, because the
    // socket is how the caller says it has gone — see [`caller_has_gone`].
    let mut writing = reading.into_inner();
    let reply = read_and_queue(&line, on, &writing);
    let _ = writeln!(writing, "{}", reply.to_json());
    let _ = writing.flush();
}

/// Whether the caller has closed the connection and stopped listening for an answer.
///
/// A client that gives up says nothing — it stops reading and its socket closes — so this is the
/// one signal that arrives at the moment it happens rather than being inferred from a clock. It is
/// what makes a request that reached Unluminous *after* its caller had gone answerable at all: the
/// deadline is measured from the moment the request was queued, and a request the listener could
/// not even accept until the window woke up looks brand new however long the caller waited for it.
/// Measured on Windows with the whole process suspended, which is exactly that shape.
///
/// The socket is put in non-blocking mode for the wait and back into blocking before the reply is
/// written, because both handles refer to one socket and the mode belongs to the socket rather than
/// to a handle. Nothing else touches it in between; this thread owns the connection.
fn caller_has_gone(stream: &TcpStream) -> bool {
    let mut byte = [0u8; 1];
    match stream.peek(&mut byte) {
        // Nought bytes with no error is the other end closed, which is what every socket API means
        // by it.
        Ok(0) => true,
        // It sent something else, which is not this protocol's business — one object a line — but
        // it is plainly still there.
        Ok(_) => false,
        Err(problem) if problem.kind() == std::io::ErrorKind::WouldBlock => false,
        // A connection that is broken is a caller that is not going to read the answer.
        Err(_) => true,
    }
}

/// Turn a line into an answer: refuse it here, or queue it and wait for the window.
fn read_and_queue(line: &str, on: &Line, stream: &TcpStream) -> Reply {
    let (name, health) = (on.program.name, &on.health);
    let Ok(value) = serde_json::from_str::<serde_json::Value>(line.trim()) else {
        return Reply::failed("", code::USAGE, "That was not a JSON object.");
    };
    let Some(request) = Request::from_json(on.program.catalogue, &value) else {
        return Reply::failed(
            "",
            code::USAGE,
            "A request needs a token and a command: {\"token\":\"...\",\"command\":\"status\"}.",
        );
    };
    // Compared in full and only after the request has parsed, so a wrong token gets the same
    // refusal whatever else was wrong with the line.
    if !same_token(&request.token, &on.expected) {
        return Reply::failed(
            &request.command,
            code::REFUSED,
            format!(
                "That is not this {name}'s token. It is in the instance file; `{} instances` finds it.",
                on.program.client
            ),
        );
    }
    let command = request.command.clone();
    // What the caller said it would wait, less the margin that lets this answer beat its socket
    // timeout. A client that said nothing gets the backstop, exactly as every client did before
    // `deadline_ms` existed.
    let said = request.deadline_ms;
    let deadline = said
        .map(|millis| {
            let asked = Duration::from_millis(millis);
            asked.saturating_sub(margin_for(asked)).max(NUDGE)
        })
        .unwrap_or(backstop(on.program));
    let (answer, wait) = mpsc::channel();
    let taken = Arc::new(AtomicBool::new(false));
    let abandoned = Arc::new(AtomicBool::new(false));
    // Nothing is queued for a caller that has already gone. A request read off a socket that is
    // closed came from a client that gave up while the listener was not running, and queueing it
    // would be exactly the fault this is here to fix, one step earlier.
    let watched = stream.set_nonblocking(true).is_ok();
    if watched && caller_has_gone(stream) {
        let _ = stream.set_nonblocking(false);
        return Reply::failed(
            &command,
            code::TIMED_OUT,
            format!(
                "The caller had closed the connection before {command} reached {name}, so it was \
                 not run. {}",
                health.what_was_seen()
            ),
        );
    }
    let pending = Pending {
        request,
        reply: Some(answer),
        taken: taken.clone(),
        abandoned: abandoned.clone(),
        queued_at: Instant::now(),
        patience: deadline,
    };
    health.queued.fetch_add(1, Ordering::SeqCst);
    // When it arrived, for a harness measuring how long the window took to answer it.
    if let Some(arrived) = on.arrived {
        arrived(&command);
    }
    if on.sender.send(pending).is_err() {
        health.queued.fetch_sub(1, Ordering::SeqCst);
        let _ = stream.set_nonblocking(false);
        return Reply::failed(&command, code::NOT_RUNNING, format!("{name} is closing."));
    }
    (on.wake)();
    let watching = watched.then_some(stream);
    let reply = wait_for_the_window(
        &command,
        Wait {
            wait: &wait,
            taken: &taken,
            abandoned: &abandoned,
            deadline,
            said,
            line: on,
            watching,
        },
    );
    // Back to blocking before the answer is written, because the mode belongs to the socket and the
    // write below is the one thing that must not come back `WouldBlock`.
    let _ = stream.set_nonblocking(false);
    reply
}

/// Ask for a frame, and ask a different way once asking this way has plainly stopped working.
///
/// A repaint request is the right wake and it is nearly always enough: the window is idle, the
/// request arrives, one repaint draws a frame and the command is answered. It is the wrong wake for a
/// run loop that is not running, which is a state a window really reaches — see [`ESCALATE`] for what
/// was measured. So the rule is written by what has been seen rather than by what should work: while
/// a frame has been drawn recently enough, ask for a repaint; once nothing has been drawn for
/// `ESCALATE`, put something on the main run loop instead.
///
/// Split out from the loop above so it can be decided about on its own, which is what
/// [`escalation_is_due`] is tested through.
fn wake_or_escalate(on: &Line) {
    match escalation_is_due(on.health.since_the_last_frame()) {
        true => (on.wake_harder)(),
        false => (on.wake)(),
    }
}

/// Whether the wake should stop being a repaint request, from how long ago the last frame was.
///
/// `None` — no frame ever drawn — is **not** escalated. A window that has not drawn its first frame
/// yet is starting up, which is the one time a silent window is ordinary, and the repaint request
/// that is already being sent is what it is waiting for.
fn escalation_is_due(since_the_last_frame: Option<Duration>) -> bool {
    since_the_last_frame.is_some_and(|silent| silent >= ESCALATE)
}

/// Wait for the window's answer, waking it again for as long as it has not picked the request up.
///
/// Three things are being watched at once and the module comment says why each matters. While the
/// request is still on the queue the window is nudged every [`NUDGE`], because one wake can be
/// dropped and a stream of them cannot. Once the window has taken it, the nudging stops and this
/// simply waits: a command the window is holding — `terminal read --wait-for`, a git action, a
/// screenshot — owns its own deadline, and `pump_control` is already keeping the window drawing for
/// it. And when the caller's deadline passes with the request **still on the queue**, it is marked
/// abandoned so that the window throws it away rather than applying it to a caller that has gone.
/// What [`wait_for_the_window`] watches while a request sits on the queue.
///
/// Grouped because the function was taking nine arguments. `command`, which names what is being
/// waited for, stays out on its own; everything here is about the wait itself.
struct Wait<'a> {
    wait: &'a mpsc::Receiver<Reply>,
    taken: &'a Arc<AtomicBool>,
    abandoned: &'a Arc<AtomicBool>,
    deadline: Duration,
    said: Option<u64>,
    line: &'a Line,
    watching: Option<&'a TcpStream>,
}

fn wait_for_the_window(command: &str, on: Wait) -> Reply {
    let (name, health) = (on.line.program.name, &on.line.health);
    let began = Instant::now();
    loop {
        match on.wait.recv_timeout(NUDGE) {
            Ok(reply) => return reply,
            Err(RecvTimeoutError::Disconnected) => {
                return Reply::failed(command, code::NOT_RUNNING, format!("{name} is closing."))
            }
            Err(RecvTimeoutError::Timeout) => {}
        }
        let picked_up = on.taken.load(Ordering::SeqCst);
        let spent = began.elapsed();
        // The caller closing the connection is the same thing as its deadline passing, and it is
        // the earlier of the two: it says so at the moment it happens rather than being inferred
        // from a clock. A request the window is already holding is left alone — it has been run.
        if !picked_up && on.watching.map(caller_has_gone).unwrap_or(false) {
            on.abandoned.store(true, Ordering::SeqCst);
            return Reply::failed(
                command,
                code::TIMED_OUT,
                format!(
                    "The caller stopped waiting for {command} after {} ms, so it was not run. {}",
                    spent.as_millis(),
                    health.what_was_seen()
                ),
            );
        }
        // A request the window is holding is given the backstop rather than the caller's deadline,
        // because a held command owns its own wait: `debug start --wait-for-pause` waits thirty
        // seconds and `git action --wait` waits thirty, and cutting those to the transport's
        // deadline would shorten every waiting command in the catalogue without saying so.
        let over = match picked_up {
            true => spent >= backstop(on.line.program),
            false => spent >= on.deadline,
        };
        if !over {
            if !picked_up {
                wake_or_escalate(on.line);
            }
            continue;
        }
        if !picked_up {
            // Marked before the reply is written, so a frame that lands between the two finds the
            // flag already set rather than running a command whose caller has been told it failed.
            on.abandoned.store(true, Ordering::SeqCst);
        }
        let ran = match picked_up {
            true => format!("{name} had taken it, so it may already have been run."),
            false => "The command was not run.".to_owned(),
        };
        let asked = on.said.unwrap_or_else(|| spent.as_millis().min(u64::MAX as u128) as u64);
        return Reply::failed(
            command,
            code::TIMED_OUT,
            format!(
                "{name} did not answer {command} within {asked} ms. {} {ran}",
                health.what_was_seen()
            ),
        );
    }
}

/// A token for this run: sixteen bytes from the operating system's own random source, in hexadecimal.
///
/// A window that cannot be given random bytes opens no channel, because a token somebody could guess is no token.
fn token() -> std::io::Result<String> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(|problem| std::io::Error::other(problem.to_string()))?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

/// Whether a request's token is this run's, compared whole so the time taken says nothing about where they differ.
fn same_token(given: &str, expected: &str) -> bool {
    given.len() == expected.len()
        && given.bytes().zip(expected.bytes()).fold(0, |seen, (one, other)| seen | (one ^ other))
            == 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sample::{ONE_AT_A_TIME, PROGRAM};
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// A window that is drawing gets the ordinary repaint request; one that has stopped gets an event
    /// on its run loop instead. The rule is written by what was measured rather than by what should
    /// work — seven thousand repaint requests reached a window that had not drawn for six minutes.
    #[test]
    fn the_wake_only_escalates_once_nothing_has_been_drawn_for_long_enough() {
        assert!(!escalation_is_due(Some(Duration::ZERO)), "a window mid-frame is fine");
        assert!(!escalation_is_due(Some(Duration::from_millis(100))));
        assert!(
            !escalation_is_due(Some(ESCALATE - Duration::from_millis(1))),
            "a window that drew a moment ago is drawing"
        );
        assert!(escalation_is_due(Some(ESCALATE)));
        assert!(escalation_is_due(Some(Duration::from_secs(359))), "what was measured");
    }

    /// A window that has never drawn a frame is starting up, which is the one time being silent is
    /// ordinary. Escalating then would post to a run loop that is about to draw anyway.
    #[test]
    fn a_window_that_has_not_drawn_its_first_frame_is_not_escalated_to() {
        assert!(!escalation_is_due(None));
    }

    /// A frame counted is a frame the escalation can see, so the two cannot come apart: `Health` is
    /// what both the refusal sentence and this decision are read from.
    #[test]
    fn a_frame_clears_the_silence_the_escalation_is_measured_against() {
        let health = Health::new();
        assert_eq!(health.since_the_last_frame(), None, "nothing drawn yet");
        health.a_frame_began();
        let since = health.since_the_last_frame().expect("a frame has been drawn");
        assert!(since < ESCALATE, "a frame just drawn is not silence: {since:?}");
        assert!(!escalation_is_due(health.since_the_last_frame()));
    }

    struct Running {
        server: Server,
        folder: PathBuf,
        woken: Arc<AtomicUsize>,
        _turn: std::sync::MutexGuard<'static, ()>,
    }

    impl Drop for Running {
        fn drop(&mut self) {
            std::fs::remove_dir_all(&self.folder).ok();
        }
    }

    fn a_server(name: &str) -> Running {
        a_server_with(name, |_| {})
    }

    /// The same, with something said about its channel first.
    fn a_server_with(name: &str, say: impl FnOnce(&mut Options)) -> Running {
        let turn = ONE_AT_A_TIME.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let folder = std::env::temp_dir().join(format!("unluminous-control-{name}"));
        std::fs::remove_dir_all(&folder).ok();
        std::fs::create_dir_all(&folder).expect("make the folder");
        std::env::set_var("SAMPLE_INSTANCES", &folder);
        let woken = Arc::new(AtomicUsize::new(0));
        let counter = woken.clone();
        let mut options = Options::new(
            &PROGRAM,
            PathBuf::from("/a/project"),
            Arc::new(move || {
                counter.fetch_add(1, Ordering::SeqCst);
            }),
        );
        say(&mut options);
        let server = Server::open(options).expect("the server should start");
        Running { server, folder, woken, _turn: turn }
    }

    fn send(port: u16, line: &str) -> String {
        use std::io::Read;
        let mut stream =
            TcpStream::connect(SocketAddr::from((Ipv4Addr::LOCALHOST, port))).expect("connect");
        stream.set_read_timeout(Some(Duration::from_secs(5))).expect("timeout");
        writeln!(stream, "{line}").expect("write");
        let mut back = String::new();
        stream.read_to_string(&mut back).expect("read");
        back
    }

    #[test]
    fn a_request_reaches_the_window_and_the_answer_comes_back() {
        let running = a_server("round-trip");
        let server = &running.server;
        let port = server.port();
        let token = server.token().to_owned();
        let caller = std::thread::spawn(move || {
            send(port, &format!("{{\"token\":\"{token}\",\"command\":\"status\"}}"))
        });
        // Stand in for the window's frame loop: wait for the request, answer it.
        //
        // **Up to thirty seconds, not two (task-2110).** This waited 200 times 10 ms, and on a
        // machine running another build the caller's thread did not get its request onto the
        // socket inside two seconds, so the release refused to run on a test of nothing but load.
        // A request that arrives answers at once, so the budget costs nothing when it passes.
        let deadline = std::time::Instant::now() + Duration::from_secs(30);
        let mut answered = false;
        while std::time::Instant::now() < deadline {
            for pending in server.take() {
                assert_eq!(pending.command(), "status");
                pending.answer(Reply::done("status", "All well", serde_json::json!({ "a": 1 })));
                answered = true;
            }
            if answered {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(answered, "the request should have reached the window");
        let back = caller.join().expect("the caller");
        assert!(back.contains("\"ok\":true"), "{back}");
        assert!(back.contains("All well"), "{back}");
        assert!(running.woken.load(Ordering::SeqCst) > 0, "the window should have been woken");
    }

    #[test]
    fn a_request_with_the_wrong_token_is_refused_without_reaching_the_window() {
        let running = a_server("wrong-token");
        let back = send(running.server.port(), "{\"token\":\"nonsense\",\"command\":\"status\"}");
        assert!(back.contains("\"ok\":false"), "{back}");
        assert!(back.contains(code::REFUSED), "{back}");
        assert!(running.server.take().is_empty(), "nothing should have been queued");
    }

    #[test]
    fn a_line_that_is_not_a_request_is_refused_rather_than_ignored() {
        let running = a_server("nonsense");
        let back = send(running.server.port(), "not json at all");
        assert!(back.contains("\"ok\":false"), "{back}");
        assert!(back.contains(code::USAGE), "{back}");
    }

    #[test]
    fn the_instance_file_is_written_while_it_runs_and_removed_when_it_stops() {
        let running = a_server("instance-file");
        let listed = instances::listed_in(&running.folder);
        assert_eq!(listed.len(), 1, "one instance should be advertised");
        assert_eq!(listed[0].port, running.server.port());
        assert_eq!(listed[0].token, running.server.token());
        assert_eq!(listed[0].pid, std::process::id());
        let folder = running.folder.clone();
        drop(running);
        assert!(
            instances::listed_in(&folder).is_empty(),
            "the instance file should go when the server does"
        );
    }

    #[test]
    fn it_listens_on_the_loopback_interface_and_nowhere_else() {
        // The one thing that must never change: a command channel reachable from the network would
        // be a text editor anybody could type into.
        let listener = bind().expect("bind");
        let address = listener.local_addr().expect("an address");
        assert!(address.ip().is_loopback(), "bound to {address}, which is not the loopback");
        assert_ne!(address.port(), 0, "the operating system should have chosen a port");
    }

    #[test]
    fn two_tokens_are_never_the_same() {
        let mut seen: Vec<String> = Vec::new();
        for _ in 0..50 {
            let token = token().expect("random bytes");
            assert_eq!(token.len(), 32, "a token is sixteen bytes in hexadecimal");
            assert!(!seen.contains(&token), "a token was handed out twice");
            seen.push(token);
        }
    }

    #[test]
    fn a_pending_dropped_without_an_answer_still_answers() {
        let (sender, receiver) = mpsc::channel();
        let pending = Pending {
            request: Request::new("t", "status", Default::default()),
            reply: Some(sender),
            taken: Arc::new(AtomicBool::new(false)),
            abandoned: Arc::new(AtomicBool::new(false)),
            queued_at: Instant::now(),
            patience: backstop(&PROGRAM),
        };
        drop(pending);
        let reply = receiver.recv().expect("a reply");
        assert!(!reply.ok, "a dropped request must not leave the caller waiting");
    }

    #[test]
    fn a_request_that_sat_on_the_queue_past_the_deadline_is_abandoned_without_being_told() {
        // The connection thread says so when it can. This is the case where it cannot: every
        // thread in the process stopped together — suspended, or a machine that slept — so nobody
        // set anything, and on waking the frame loop can reach the request first. Measured on
        // Windows with the whole process suspended, where the flag alone let `run add` be applied
        // a second after the caller had been told it timed out.
        let (sender, _receiver) = mpsc::channel();
        let pending = Pending {
            request: Request::new("t", "run.add", Default::default()),
            reply: Some(sender),
            taken: Arc::new(AtomicBool::new(false)),
            abandoned: Arc::new(AtomicBool::new(false)),
            queued_at: Instant::now() - Duration::from_secs(30),
            patience: Duration::from_secs(15),
        };
        assert!(pending.was_abandoned(), "nobody is waiting for this any more");
        // And one queued a moment ago is not, however long its caller said it would wait.
        let (sender, _receiver) = mpsc::channel();
        let fresh = Pending {
            request: Request::new("t", "run.add", Default::default()),
            reply: Some(sender),
            taken: Arc::new(AtomicBool::new(false)),
            abandoned: Arc::new(AtomicBool::new(false)),
            queued_at: Instant::now(),
            patience: Duration::from_millis(50),
        };
        assert!(!fresh.was_abandoned());
    }

    #[test]
    fn a_request_is_answered_even_when_the_first_wake_is_lost() {
        // `task-1691`. egui drops a repaint request it is already serving and eframe drops one it
        // decides is outdated, so a wake sent once can simply vanish — which is what left four
        // connection threads parked on their deadlines with the queue full. The stand-in window
        // here does exactly that: it ignores the first wake altogether and only looks at the queue
        // on a later one. It fails on the code as it was, because that code woke once.
        let running = a_server("lost-wake");
        let port = running.server.port();
        let token = running.server.token().to_owned();
        let caller = std::thread::spawn(move || {
            send(port, &format!("{{\"token\":\"{token}\",\"command\":\"status\"}}"))
        });
        let server = &running.server;
        let mut answered = false;
        for _ in 0..400 {
            // The first wake is thrown on the floor. Nothing drains the queue until a second one
            // arrives, which only happens because the listener keeps nudging.
            if running.woken.load(Ordering::SeqCst) > 1 {
                for pending in server.take() {
                    pending.answer(Reply::done("status", "All well", serde_json::json!({})));
                    answered = true;
                }
            }
            if answered {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(answered, "a request whose first wake was lost should still be answered");
        let back = caller.join().expect("the caller");
        assert!(back.contains("\"ok\":true"), "{back}");
        assert!(
            running.woken.load(Ordering::SeqCst) > 1,
            "the listener should wake the window again while the request is still queued"
        );
    }

    #[test]
    fn the_window_is_left_alone_once_it_has_taken_the_request() {
        // The other half of the rule above. A command the window is holding — a search, a git
        // action, `terminal read --wait-for` — must not have the window woken twenty times a
        // second for the minutes it may wait, so the nudging stops the moment it is picked up.
        let running = a_server("stop-nudging");
        let port = running.server.port();
        let token = running.server.token().to_owned();
        let caller = std::thread::spawn(move || {
            send(port, &format!("{{\"token\":\"{token}\",\"command\":\"status\"}}"))
        });
        let mut held = Vec::new();
        for _ in 0..200 {
            held.extend(running.server.take());
            if !held.is_empty() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(held.len(), 1, "the request should have reached the window");
        let after_taking = running.woken.load(Ordering::SeqCst);
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(
            running.woken.load(Ordering::SeqCst),
            after_taking,
            "a request the window is holding should not go on waking it"
        );
        held.pop().expect("the request").answer(Reply::done(
            "status",
            "All well",
            serde_json::Value::Null,
        ));
        caller.join().expect("the caller");
    }

    #[test]
    fn a_request_the_caller_gave_up_on_is_marked_abandoned_and_never_run() {
        // `task-1691` measured `run add`, `run remove` and `run rerun` each reporting a timeout and
        // each having been applied. The window does not drain the queue at all here, so the
        // deadline passes with the request still on it.
        let running = a_server("abandoned");
        let port = running.server.port();
        let token = running.server.token().to_owned();
        let caller = std::thread::spawn(move || {
            send(
                port,
                &format!("{{\"token\":\"{token}\",\"command\":\"run.add\",\"deadline_ms\":600}}"),
            )
        });
        let back = caller.join().expect("the caller");
        assert!(back.contains("\"ok\":false"), "{back}");
        assert!(back.contains(code::TIMED_OUT), "{back}");
        assert!(back.contains("The command was not run"), "{back}");
        // Whatever the window picks up afterwards says it must be thrown away rather than applied.
        let waiting = running.server.take();
        assert_eq!(waiting.len(), 1, "the request is still on the queue");
        assert!(waiting[0].was_abandoned(), "a request the caller gave up on must not be run");
    }

    #[test]
    fn a_caller_that_closed_the_connection_is_never_waited_for() {
        // What a client that has timed out really does: it writes the request, stops reading and
        // its socket closes. That is the earliest and most certain sign the caller has gone, and it
        // is the one that covers a request which reached Unluminous *after* its caller gave up — where
        // the deadline, measured from the moment the request was queued, sees a brand new request.
        let running = a_server("caller-gone");
        let port = running.server.port();
        let token = running.server.token().to_owned();
        {
            let mut stream =
                TcpStream::connect(SocketAddr::from((Ipv4Addr::LOCALHOST, port))).expect("connect");
            writeln!(stream, "{{\"token\":\"{token}\",\"command\":\"run.add\"}}").expect("write");
            stream.flush().expect("flush");
        } // and closed, with nobody reading the answer
          // Long enough for the connection thread to have looked at the socket at least twice.
        std::thread::sleep(NUDGE * 6);
        // Either it was never queued, or what was queued says it must not be run. Both are the
        // property; which one happens depends on whether the close arrived before the request had
        // been read, and that is the network's business rather than Unluminous's.
        for pending in running.server.take() {
            assert!(
                pending.was_abandoned(),
                "a request whose caller has gone must not be run: {}",
                pending.command()
            );
        }
    }

    #[test]
    fn the_timeout_says_whether_the_window_is_drawing_or_has_stopped() {
        // What the ticket's agent had to run `sample` on the process to find out. The listener
        // already knows all three numbers, so a caller that times out is told them.
        let health = Health::new();
        health.queued.fetch_add(4, Ordering::SeqCst);
        let never = health.what_was_seen();
        assert!(never.contains("no frame at all"), "{never}");
        assert!(never.contains("4 requests are queued"), "{never}");

        health.a_frame_began();
        let drawing = health.what_was_seen();
        assert!(drawing.contains("busy rather than stopped"), "{drawing}");

        // A frame that was drawn a minute ago is a window that has stopped, which is the whole
        // distinction. The stamp is written directly because a test cannot wait a minute.
        health.last_frame_ms.store(1, Ordering::SeqCst);
        std::thread::sleep(STOPPED + Duration::from_millis(200));
        let stopped = health.what_was_seen();
        assert!(stopped.contains("not drawing rather than busy"), "{stopped}");
    }

    #[test]
    fn a_frame_is_counted_by_the_one_thing_the_window_does_once_a_frame() {
        let running = a_server("frames");
        assert_eq!(running.server.health.frames.load(Ordering::SeqCst), 0);
        assert!(running.server.health.since_the_last_frame().is_none());
        running.server.take();
        running.server.take();
        assert_eq!(running.server.health.frames.load(Ordering::SeqCst), 2);
        assert!(running.server.health.since_the_last_frame().is_some());
    }

    #[test]
    fn a_duration_is_spelled_in_the_units_a_person_reads_it_in() {
        assert_eq!(spell(Duration::from_millis(16)), "16 ms");
        assert_eq!(spell(Duration::from_millis(65_041)), "65.0 s");
    }

    #[test]
    fn the_margin_is_a_share_of_the_deadline_up_to_half_a_second() {
        // Measured against a real window: 300 ms off fifteen seconds lost the race to the client's
        // own socket timeout often enough to matter, because the wait wakes on a 50 ms tick and the
        // client's clock starts first.
        assert_eq!(margin_for(Duration::from_millis(15_000)), MARGIN);
        assert_eq!(margin_for(Duration::from_millis(3_000)), Duration::from_millis(300));
        assert_eq!(margin_for(Duration::from_millis(800)), Duration::from_millis(80));
    }

    /// A channel its host has not enabled does not exist: no port, no file, no token.
    #[test]
    fn a_channel_that_starts_closed_stays_closed_until_the_host_enables_it() {
        static CLOSED: Program = Program { channel: Channel::ClosedUnlessEnabled, ..PROGRAM };
        let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let folder = std::env::temp_dir().join("unluminous-control-closed");
        std::fs::remove_dir_all(&folder).ok();
        std::env::set_var("SAMPLE_INSTANCES", &folder);
        let options = || Options::new(&CLOSED, PathBuf::from("/a/project"), Arc::new(|| {}));
        assert!(!options().enabled, "closed is what it starts as");
        assert!(Server::open(options()).is_none());
        assert!(!folder.exists(), "nothing was written, not even the folder");

        let server = Server::open(Options { enabled: true, ..options() }).expect("it opens");
        assert_eq!(instances::listed_in(&folder).len(), 1);
        drop(server);
        assert!(instances::listed_in(&folder).is_empty());
        std::fs::remove_dir_all(&folder).ok();
    }

    /// Turning the channel off closes the port, rather than leaving a listener nobody advertises.
    #[test]
    fn dropping_the_server_lets_go_of_the_port() {
        let running = a_server("port-given-back");
        let port = running.server.port();
        drop(running);
        let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
        let deadline = Instant::now() + Duration::from_secs(30);
        while Instant::now() < deadline {
            // Nothing else can be given the port while this listener has it, so being given it is the proof.
            if TcpListener::bind(address).is_ok() {
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        panic!("port {port} is still held");
    }

    /// A refused command never reaches the host, and what is refused is asked at the moment it is taken.
    #[test]
    fn the_host_can_refuse_a_command_before_it_is_given_it() {
        let locked = Rc::new(std::cell::Cell::new(true));
        let asks = locked.clone();
        let running = a_server_with("refused", |options| {
            options.refuse = Some(Rc::new(move |request: &Request| {
                (asks.get() && request.command != "status").then(|| Failure {
                    code: "locked".to_owned(),
                    message: "The vault is locked.".to_owned(),
                })
            }));
        });
        let (port, token) = (running.server.port(), running.server.token().to_owned());
        let ask = move |command: &str| {
            let line = format!("{{\"token\":\"{token}\",\"command\":\"{command}\"}}");
            std::thread::spawn(move || send(port, &line))
        };
        let answer_all = |caller: std::thread::JoinHandle<String>| {
            let mut reached = Vec::new();
            while !caller.is_finished() {
                for pending in running.server.take() {
                    reached.push(pending.command().to_owned());
                    pending.answer(Reply::done("", "ran", serde_json::Value::Null));
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            (caller.join().expect("the caller"), reached)
        };
        let (back, reached) = answer_all(ask("tab.list"));
        assert!(back.contains("\"code\":\"locked\""), "{back}");
        assert!(reached.is_empty(), "the host was given {reached:?}");
        assert_eq!(answer_all(ask("status")).1, ["status"]);
        // A guessed name is the command it means before it is judged, so it is no way round.
        let (back, reached) = answer_all(ask("terminal.open"));
        assert!(back.contains("locked") && back.contains("tab.open"), "{back}");
        assert!(reached.is_empty());

        let held = Request::new("", "tab.list", Default::default());
        assert!(
            running.server.refusal(&held).is_some(),
            "asked again before a held answer is given"
        );
        locked.set(false);
        assert!(running.server.refusal(&held).is_none());
        assert_eq!(answer_all(ask("tab.list")).1, ["tab.list"]);
    }
}
