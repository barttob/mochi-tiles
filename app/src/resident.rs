//! The start role: the program that stays. Its main thread hears that something about a window changed, looks what is true
//! now, tells the world, and hands the places that follow to the Mover. It moves nothing itself.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::process;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use mochi_core::geometry::Rect;
use mochi_core::json::Json;
use mochi_core::keys::vk;
use mochi_core::poke::{self, Answer, Fields};
use mochi_core::snap::Dir;
use mochi_glaze::{Palette, Theme};
use mochi_look::LookWatch;
use mochi_windows::monitors::{self, Monitor};
use mochi_windows::pipe::{self, PipeServer};
use mochi_windows::placement::{self, MoveNews, MoveWatch};
use mochi_windows::tasks::{self, TaskWatcher, WatchNews};
use mochi_windows::toplevel::{self, AppWindow, WindowId};
use mochi_windows::window::{self, Waker, Window, WindowEvent, WindowKind, WindowSpec};
use mochi_windows::{appbar, desktops, system, tiles};
use tiles_core::Id;
use tiles_core::arrangement::{self, Kept};
use tiles_core::command::{Command, Request};
use tiles_core::config::{Config, ESCAPE, Treat, is_news};
use tiles_core::layout::Layout;
use tiles_core::sheet::sheet;
use tiles_core::status;
use tiles_core::tree::Axis;
use tiles_core::why::Reason;
use tiles_core::world::{Screen, World};
use tiles_windows::desktops::{Desktops, On};
use tiles_windows::hiding::{is_in_sight, is_marked};
use tiles_windows::mouse::{self, MouseNews, MouseWatch, OwnWindows};
use tiles_windows::moves::LocationWatch;
use tiles_windows::state::Border;
use tiles_windows::{limits, state};

use crate::ask::ask;
use crate::bar::Bar;
use crate::drag::{Drag, Hold};
use crate::found::{Before, compare, examine, owner, screens};
use crate::games::Games;
use crate::memory::Memory;
use crate::mover::{Front, Hide, Mover, MoverNews, Place, Wanted};
use crate::overlay::Overlay;
use crate::overview::Choice;
use crate::shortcuts::{HELD, MODE, Shortcuts};
use crate::tabs::{self, Press, Tabs};
use crate::watch::Watcher;
use crate::why::{self, Known};
use crate::{crash, found, settings, update, view, way_back};

/// Looks at windows that moved, once they have been still for `STILL`.
const LOOK: usize = 1;
const LOOK_MS: u32 = 50;
const STILL: Duration = Duration::from_millis(150);
/// Looks at the screens, once Windows has been quiet about them: it tells several times and moves windows meanwhile.
const SCREENS: usize = 2;
const SCREENS_MS: u32 = 500;
/// Looks again at windows that were covered without a reason to be seen, once Windows had time to say that it shows another
/// virtual desktop.
const COVERED: usize = 4;
const COVERED_MS: u32 = 100;
const COVERED_FOR: Duration = Duration::from_millis(80);
/// How long Windows goes on moving windows after that.
const UNSETTLED: Duration = Duration::from_secs(3);
/// How often a program may move its window out of its tile within `STRAY` before the window floats.
const STRAYS: u8 = 2;
const STRAY: Duration = Duration::from_secs(5);
/// How long the pointer has to be on a window for that to get the keyboard: those that it only crosses are left out.
const HOVER: usize = 6;
const HOVER_MS: u32 = 40;
/// For how long a place that was chosen for the next window is kept: one that is forgotten there would surprise.
const CHOSEN: usize = 7;
const CHOSEN_MS: u32 = 30_000;
/// How often it is asked whether a day has passed since the last look for a new version, while the settings want that.
const UPDATE: usize = 8;
const UPDATE_MS: u32 = 6 * 60 * 60 * 1000;
/// For how long a window that opens without the keyboard is kept from taking it.
const QUIET: Duration = Duration::from_secs(1);
/// For how long after another program asked for a window the one before it is kept from coming back. Shorter than anybody chooses
/// another one, and longer than a switcher takes to close.
const HANDOVER: Duration = Duration::from_millis(100);
/// How often a window that the user drags is looked at on its way.
const STEP: Duration = Duration::from_millis(15);
/// How long after a window was snapped the windows to pick from may come.
const PICKER: Duration = Duration::from_millis(700);
/// How much one press makes a window larger, as a share of what it divides with the one beside it.
const GROW: f32 = 0.05;
/// How long another process waits for an answer, and for every window to be back.
const ANSWER: Duration = Duration::from_millis(500);
/// How long the pipe waits for this thread.
const BUSY: Duration = Duration::from_secs(2);
const BACK: Duration = Duration::from_secs(10);
/// What commands for the master layout answer in another one.
const NO_MASTER: &str = "only the master layout has large windows; `layout.use master` changes to it";

/// Runs until `quit` is asked for, by the settings in a file, with `only` for the windows of that program.
pub fn start(settings: Option<PathBuf>, only: Option<String>) -> Result<(), String> {
    let heard = Rc::new(Heard::default());
    let run: Rc<RefCell<Option<Run>>> = Rc::default();
    let on_event = run.clone();
    let spec = WindowSpec { title: "Mochi Tiles", kind: WindowKind::Hidden, rect: Rect::default() };
    let window = Window::create(&spec, move |window, event| {
        // Busy only while it starts, which ends by catching up with what came meanwhile.
        if let Ok(mut run) = on_event.try_borrow_mut()
            && let Some(run) = run.as_mut()
        {
            run.event(window, event);
        }
    })
    .map_err(|error| error.to_string())?;

    let main = window::current_thread_id();
    let (asker, asked) = mpsc::channel();
    let waker = window.waker();
    // The pipe has one owner in each session, and so has Mochi Tiles.
    let server = PipeServer::start_at(&tiles::pipe_name(), move |line| {
        let ask = match Request::read(&line, crate::ask::now()) {
            Ok(Request::Run(Command::Quit)) => {
                window::quit_thread(main);
                return "ok".into();
            }
            Ok(ask) => ask,
            Err(error) => return poke::reply_line(&Err(error)),
        };
        let (answer, reply) = Answer::channel();
        let sent = asker.send((ask, answer, Instant::now())).is_ok();
        waker.wake();
        let reply = if sent { reply.recv_timeout(BUSY).ok() } else { None };
        poke::reply_line(&reply.unwrap_or_else(|| Err("Mochi Tiles is busy; try again".into())))
    });
    let _server = server.map_err(|error| {
        if error.message().contains("already running") {
            return "Mochi Tiles runs already; `mochi-tiles quit` ends it".to_string();
        }
        error.to_string()
    })?;
    system::quit_on_console_close(main);

    let (tell, changes) = mpsc::channel();
    let waker = window.waker();
    let on_change = move |config| {
        let _ = tell.send(config);
        waker.wake();
    };
    let (config, _file) = settings::follow(settings, on_change)?;
    let waker = window.waker();
    let desktops_changed = Arc::new(AtomicBool::new(false));
    let tell = desktops_changed.clone();
    let on_desktops = move || {
        tell.store(true, Ordering::Release);
        waker.wake();
    };
    let _shown = desktops::watch(on_desktops).map_err(|error| error.to_string())?;
    let desktops = Desktops::new();
    let monitors = found::monitors();
    let new = World::new(screens(&monitors), &config).ok_or("there is no screen")?;
    let (mover, news) = Mover::start(way_back::default_state()?, window.waker())?;
    // Now that what a run that died had hidden is in sight again.
    let (memory, text) = Memory::start(only.as_deref());
    let last = text.and_then(|text| found::go_on(&text, &config, only.as_deref(), &monitors, &desktops));
    let (mut others, kept, reasons) = match last {
        Some(Before { worlds, kept, reasons }) => (worlds, kept, reasons),
        None => (HashMap::new(), HashMap::new(), HashMap::new()),
    };
    let world = others.remove(desktops.shown()).unwrap_or(new);
    // Whoever looks at a window goes on doing so, also when its workspace was not the one shown.
    heard.activated.set(toplevel::foreground().map(|front| toplevel::root_owner(front).raw()));
    let strays = HashMap::new();
    let taken = kept.keys().copied().collect();
    let (press, presses) = mpsc::channel();
    let (choose, choices) = mpsc::channel();
    let (settled, heard_too) = (HashMap::new(), heard.clone());
    let shortcuts = Shortcuts::register(window, config.shortcuts());
    let (tell, looks) = mpsc::channel();
    let waker = window.waker();
    let look = LookWatch::start(move |theme| {
        let _ = tell.send(theme);
        waker.wake();
    });
    *run.borrow_mut() = Some(Run {
        config,
        changes,
        mistake: None,
        only,
        world,
        others,
        desktops,
        desktops_changed,
        covered: HashMap::new(),
        monitors,
        mover,
        news,
        settled,
        strays,
        taken,
        reasons,
        kept,
        memory,
        bar: Bar::start(),
        asked,
        watchers: Vec::new(),
        shortcuts,
        games: Games::new(window.waker()),
        theme: None,
        mode: None,
        mouse: None,
        drag: None,
        over: None,
        hold: None,
        landing: None,
        chosen: false,
        overview: None,
        sheet: None,
        choose,
        choices,
        pictured: Instant::now(),
        waker: window.waker(),
        tabs: None,
        press,
        presses,
        look,
        looks,
        turned: false,
        turning: false,
        turns: 0,
        unsnapped: None,
        snapped: HashSet::new(),
        quiet: HashMap::new(),
        handed: None,
        last_front: None,
        starting: true,
        changing: false,
        changed: None,
        swept: HashSet::new(),
        paused: false,
        heard: heard_too,
    });

    let _watches = heard.listen(window)?;
    if let Some(run) = run.borrow_mut().as_mut() {
        run.look_at_all();
        run.catch_up(window);
        run.starting = false;
        if run.config.updates.daily {
            look_daily(window, true);
        }
    }
    update::tidy();
    if crash::is_news() {
        eprintln!("mochi-tiles: it crashed since you last started it; `mochi-tiles crashes` says how");
        show("Mochi Tiles crashed last time. `mochi-tiles crashes` says how");
    } else if let Some(run) = run.borrow().as_ref() {
        show_taken(&run.shortcuts.taken());
    }
    window.waker().wake();
    window::run_message_loop();
    // First the windows go back, then the pipe closes: whoever asked to quit waits for that.
    drop(run.borrow_mut().take());
    Ok(())
}

/// Asks the Mochi Tiles that runs to quit, and waits until every window is back. False when none runs.
pub fn quit() -> Result<bool, String> {
    let asked = || ask(&Request::Run(Command::Quit));
    match asked() {
        None => return Ok(false),
        Some(reply) => reply.map(drop)?,
    }
    let since = Instant::now();
    while asked().is_some_and(|reply| reply.is_ok()) {
        if since.elapsed() > BACK {
            return Err("Mochi Tiles does not end".into());
        }
        thread::sleep(Duration::from_millis(30));
    }
    if way_back::default_state()?.exists() {
        return Err(
            "some windows are not back yet: their program hangs or wants another size, or Explorer is away, and then they come as soon as it \
             is there; `mochi-tiles restore` tries again"
                .into()
        );
    }
    Ok(true)
}

/// The colours of the windows' borders.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Borders {
    in_use: [u8; 3],
    other: [u8; 3],
}

impl Borders {
    /// Windows draws borders opaque, so the theme's, which lets the surface show through, is mixed with it here.
    fn of(palette: &Palette) -> Self {
        let other = palette.surface.mix(palette.border, f32::from(palette.border.a) / 255.0);
        let [in_use, other] = [palette.accent, other].map(|colour| [colour.r, colour.g, colour.b]);
        Self { in_use, other }
    }
}

/// Has Mochi Shell show a few words for a moment, if it runs. Never waits.
fn show(text: &str) {
    let line = format!("run blob.peek {text}");
    let ask = move || pipe::send(&line, ANSWER);
    // Without the shell nobody shows it, which is no loss.
    let _ = thread::Builder::new().name("tiles-show".into()).spawn(ask);
}

/// Has a process of its own look, which also asks and downloads: this one neither waits nor goes online.
fn look_for_update(way: &'static str) {
    let look = move || {
        let looks = std::env::current_exe().and_then(|exe| process::Command::new(exe).args(["update", way]).spawn());
        // Not a word when nobody asked; the next one may start.
        if looks.is_err() && way == "--ask" {
            show("Mochi Tiles cannot look for a new version");
        }
    };
    let _ = thread::Builder::new().name("tiles-update".into()).spawn(look);
}

/// Looks now and from time to time, or not any more.
fn look_daily(window: Window, daily: bool) {
    if daily {
        look_for_update("--daily");
        window.set_timer(UPDATE, UPDATE_MS);
    } else {
        window.kill_timer(UPDATE);
    }
}

/// Says which shortcuts do nothing, since another program has them.
fn show_taken(taken: &[String]) {
    match taken {
        [] => {}
        [one] => show(&format!("Another program has {one}")),
        [one, two] => show(&format!("Another program has {one} and {two}")),
        // A tiling program that runs beside this one has most of them.
        _ => show(&format!("Other programs have {} shortcuts; `mochi-tiles why` names them", taken.len())),
    }
}

/// What Windows told since the main thread last had time. Its callbacks may come while the thread is busy (COM lets them
/// in), so they only take notes.
#[derive(Default)]
struct Heard {
    /// Windows to look at again.
    changed: RefCell<Vec<WindowId>>,
    /// The window that came to the front last.
    activated: Cell<Option<Id>>,
    /// Windows of the world that moved, and when last.
    moved: RefCell<HashMap<Id, Instant>>,
    /// The window the user holds, or let go a moment ago.
    held: Cell<Option<Id>>,
    let_go: Cell<bool>,
    /// This drag was not looked at yet.
    just_held: Cell<bool>,
    /// When it was last looked at on its way.
    stepped: Cell<Option<Instant>>,
    /// Where the pointer was then.
    let_go_at: Cell<Option<(i32, i32)>>,
    /// Windows whose programs asked for attention, and those of the world that did so before: some ask twice a second.
    calling: RefCell<Vec<Id>>,
    urgent: RefCell<Vec<Id>>,
    /// The world's windows in sight.
    known: RefCell<HashSet<Id>>,
    /// Windows whose titles are on tabs.
    tabbed: RefCell<HashSet<Id>>,
    /// Windows looked at with a title, whose later titles change nothing.
    named: RefCell<HashSet<Id>>,
}

impl Heard {
    fn listen(self: &Rc<Self>, window: Window) -> Result<(TaskWatcher, MoveWatch, LocationWatch), String> {
        let heard = self.clone();
        let tasks = TaskWatcher::start(false, move |news| {
            let note = |id: WindowId| {
                let mut changed = heard.changed.borrow_mut();
                // One message for all that come together.
                if changed.is_empty() {
                    window.waker().wake();
                }
                if !changed.contains(&id) {
                    changed.push(id);
                }
            };
            match news {
                WatchNews::Changed(id) => note(id),
                WatchNews::Activated(Some(id)) => {
                    heard.activated.set(Some(toplevel::root_owner(id).raw()));
                    note(id);
                }
                WatchNews::Redrawn(id) if !heard.named.borrow().contains(&id.raw()) => note(id),
                WatchNews::Replaced { old, new } => [old, new].into_iter().for_each(note),
                // No window is in use any more, which its border shows.
                WatchNews::Activated(None) => window.waker().wake(),
                WatchNews::Flash(id) => {
                    let id = toplevel::root_owner(id).raw();
                    let mut calling = heard.calling.borrow_mut();
                    if !calling.contains(&id) && !heard.urgent.borrow().contains(&id) {
                        calling.push(id);
                        window.waker().wake();
                    }
                }
                WatchNews::Redrawn(id) if heard.tabbed.borrow().contains(&id.raw()) => window.waker().wake(),
                WatchNews::Redrawn(_) => {}
            }
        });
        let heard = self.clone();
        let drags = MoveWatch::start(move |news| match news {
            MoveNews::Start(id) => {
                heard.held.set(Some(id.raw()));
                heard.let_go.set(false);
                heard.just_held.set(true);
                window.waker().wake();
            }
            MoveNews::End(id) => {
                heard.let_go.set(true);
                // With Shift it goes to one of Snap's zones.
                heard.let_go_at.set(placement::pointer().filter(|_| !window::key_down(vk::SHIFT)));
                window.waker().wake();
                heard.note_moved(window, id.raw());
            }
        });
        let heard = self.clone();
        let moves = LocationWatch::start(move |id| {
            if heard.known.borrow().contains(&id.raw()) {
                heard.note_moved(window, id.raw());
                let is_held = heard.held.get() == Some(id.raw()) && !heard.let_go.get();
                if is_held && heard.stepped.get().is_none_or(|last| last.elapsed() >= STEP) {
                    heard.stepped.set(Some(Instant::now()));
                    window.waker().wake();
                }
            }
        });
        Ok((tasks.map_err(|error| error.to_string())?, drags, moves))
    }

    fn note_moved(&self, window: Window, id: Id) {
        let mut moved = self.moved.borrow_mut();
        if moved.is_empty() {
            window.set_timer(LOOK, LOOK_MS);
        }
        moved.insert(id, Instant::now());
    }
}

struct Run {
    config: Config,
    /// The settings each time their file changed, or what is wrong with it.
    changes: Receiver<Result<Config, String>>,
    /// What is wrong with it now. Until it is right the settings before that stay.
    mistake: Option<String>,
    only: Option<String>,
    /// Of the virtual desktop shown.
    world: World,
    /// Those of the other ones that were shown before, by the id of the desktop.
    others: HashMap<String, World>,
    desktops: Desktops,
    /// Windows said that something about them is different, and they were not looked at since.
    desktops_changed: Arc<AtomicBool>,
    /// Windows that something covered while their desktop was shown, or so it seemed, and since when.
    covered: HashMap<Id, Instant>,
    monitors: Vec<Monitor>,
    mover: Mover,
    news: Receiver<MoverNews>,
    /// What each window was asked for last, and what came of it.
    settled: HashMap<Id, (Rect, Rect)>,
    /// The windows that were ever arranged and may be changed still, also those that are forgotten for now.
    taken: HashSet<Id>,
    /// How often windows left their tile by themselves, and when last.
    strays: HashMap<Id, (u8, Instant)>,
    /// What decided about each window of the world.
    reasons: HashMap<Id, Reason>,
    /// Whose each window of the world is, and what the settings said to do with it.
    kept: HashMap<Id, Kept>,
    memory: Memory,
    bar: Bar,
    /// With when: whoever asked was told that nothing came of it if that is too long ago.
    asked: Receiver<(Request, Answer, Instant)>,
    /// The processes that are told of each change.
    watchers: Vec<Watcher>,
    shortcuts: Shortcuts,
    games: Games,
    /// None until the look is read, a moment after the start.
    theme: Option<Theme>,
    /// The keys of [mode.<name>] count now.
    mode: Option<Mode>,
    /// Hears windows being dragged with Mod held; None while nothing may be, and then there is no hook.
    mouse: Option<Mouse>,
    /// The window that is.
    drag: Option<Drag>,
    /// The window that the pointer came to a moment ago.
    over: Option<WindowId>,
    /// The tile that Windows moves or resizes for the user.
    hold: Option<Hold>,
    /// Shows where a tile would land, and what it shows; None while none is moved.
    landing: Option<(Overlay, Option<Rect>)>,
    /// The picture of all workspaces, while it is on show, and what comes of it.
    overview: Option<Overlay>,
    /// The list of shortcuts, while it is on show, and the window that was in front then. Escape is ours meanwhile.
    sheet: Option<(Overlay, Option<WindowId>)>,
    choose: Sender<(Choice, Instant)>,
    choices: Receiver<(Choice, Instant)>,
    /// When it was opened last.
    pictured: Instant,
    waker: Waker,
    /// The tabs of groups. None while there is no group.
    tabs: Option<Tabs>,
    /// What is pressed on them.
    press: Sender<Press>,
    presses: Receiver<Press>,
    /// A place for the next window was just chosen.
    chosen: bool,
    look: LookWatch,
    looks: Receiver<Theme>,
    /// The world's window in use is to come to the front with the next arrangement.
    turned: bool,
    /// The Mover is at that. Until then Windows' window in front is not the one in use.
    turning: bool,
    /// How often something was to come to the front.
    turns: u64,
    /// The tile that Windows snapped last, and when.
    unsnapped: Option<(Id, Instant)>,
    /// The tiles that Windows says are snapped.
    snapped: HashSet<Id>,
    /// Windows that opened a moment ago, and are not to have the keyboard, by a rule.
    quiet: HashMap<Id, Instant>,
    /// The window that another program asked for last, and when.
    handed: Option<(Id, Instant)>,
    /// The window in front before one of those came.
    last_front: Option<WindowId>,
    /// The windows that are open already are being looked at.
    starting: bool,
    /// The screens are changing: what the world knows of them is not true now.
    changing: bool,
    /// When they last had changed.
    changed: Option<Instant>,
    /// The windows that Windows minimised with their screen, until they are back.
    swept: HashSet<Id>,
    /// Nothing is moved now. The world still hears what opens and closes.
    paused: bool,
    heard: Rc<Heard>,
}

struct Mouse {
    /// What it was started for.
    wants: (Option<u32>, bool),
    windows: OwnWindows,
    news: Receiver<MouseNews>,
    _watch: MouseWatch,
}

/// A mode that is on.
struct Mode {
    name: String,
    /// What is shown of it, and where.
    words: [String; 3],
    screen: Screen,
    _overlay: Overlay,
}

impl Run {
    fn event(&mut self, window: Window, event: WindowEvent) {
        match event {
            WindowEvent::Wake => self.catch_up(window),
            WindowEvent::Timer(LOOK) => self.look_at_moved(window),
            WindowEvent::Timer(MODE) => {
                self.end_mode();
                self.catch_up(window);
            }
            WindowEvent::Timer(HELD) => self.shortcuts.look_at_held(),
            WindowEvent::Hotkey(id) => {
                if let Some(command) = self.shortcuts.pressed(id) {
                    // Whoever pressed it sees that nothing came of it.
                    let _ = self.run_and_point(&command, toplevel::foreground());
                    self.catch_up(window);
                }
            }
            WindowEvent::Timer(HOVER) => {
                window.kill_timer(HOVER);
                self.go_to_hovered();
            }
            WindowEvent::Timer(CHOSEN) => {
                window.kill_timer(CHOSEN);
                self.worlds().for_each(World::forget_next);
                self.catch_up(window);
            }
            WindowEvent::Timer(COVERED) => {
                window.kill_timer(COVERED);
                self.heard.changed.borrow_mut().extend(self.covered.keys().map(|id| WindowId::from_raw(*id)));
                self.catch_up(window);
            }
            WindowEvent::Timer(UPDATE) => look_for_update("--daily"),
            WindowEvent::DisplayChanged => self.screens_change(window),
            // After sleep everything is looked at again as well.
            WindowEvent::SettingChanged | WindowEvent::TimeChanged => {
                window.set_timer(SCREENS, SCREENS_MS);
            }
            WindowEvent::Timer(SCREENS) => {
                window.kill_timer(SCREENS);
                // The colours, dark mode or the wallpaper may be what changed.
                self.look.refresh();
                let monitors = found::monitors();
                // Without any, Windows tells again as soon as there is one.
                if !monitors.is_empty() {
                    self.changing = false;
                    if !is_same(&monitors, &self.monitors) {
                        self.changed = Some(Instant::now());
                    }
                    self.monitors = monitors;
                    let floating = self.floating();
                    let now = screens(&self.monitors);
                    self.worlds().for_each(|world| world.set_screens(now.clone()));
                    self.note_floats(&floating, None);
                    self.look_at_all();
                }
                self.catch_up(window);
            }
            _ => {}
        }
    }

    /// Nothing is moved until Windows has been quiet about its screens.
    fn screens_change(&mut self, window: Window) {
        self.changing = true;
        self.close_sheet();
        window.set_timer(SCREENS, SCREENS_MS);
    }

    /// Whether Windows may be moving and minimising windows for a screen that came or went. None of that counts.
    fn is_unsettled(&self) -> bool {
        self.changing
            || self.changed.is_some_and(|since| since.elapsed() < UNSETTLED)
            // Windows tells of it a while after it has begun.
            || !is_same(&found::monitors(), &self.monitors)
    }

    /// Whether Windows minimised the window, which is of this world, because its screen went away, as it does unless it is
    /// told not to.
    fn is_swept(&self, world: &World, id: Id) -> bool {
        let is_gone = |screen: &Screen| !screens(&found::monitors()).iter().any(|other| other.key == screen.key);
        self.swept.contains(&id) || world.screen_of(id).is_some_and(is_gone) || self.is_unsettled() && world.is_away(id)
    }

    /// Does what a script, Pop or the Bar asks for.
    fn run_for_another(&mut self, command: &Command) -> Result<(), String> {
        if self.paused && !command.works_paused() {
            return Err("Mochi Tiles is paused; `tiles.pause` has it go on".into());
        }
        // Pop, which a command may come from, is in front until it has closed. Then nothing is for a moment.
        let front = toplevel::foreground().filter(|front| !is_pop(*front));
        // The one before Pop, also when it is none of ours: a command must not hit another window than its user was in.
        let last = self.last_front.filter(|last| state::look(*last).is_ok());
        self.run_and_point(command, front.or(last).or(self.world.focused().map(WindowId::from_raw)))
    }

    /// Has the pointer go along to where a command leads, if the settings want that.
    fn run_and_point(&mut self, command: &Command, front: Option<WindowId>) -> Result<(), String> {
        let at = |world: &World| (world.focused(), world.current().screen.key.clone());
        let before = at(&self.world);
        let done = self.run(command, front);
        let moved = matches!(command, Command::Move(_) | Command::MoveWorkspace(_)) && done.is_ok();
        if self.config.mouse.follow && (moved || at(&self.world) != before) {
            let place = self.world.places().into_iter().find(|(id, _)| Some(*id) == self.world.focused());
            let place = place.map_or(self.world.current().screen.work, |(_, place)| place);
            let is_there = |(x, y)| place.overlaps(&Rect::new(x, y, 1, 1));
            if !placement::pointer().is_some_and(is_there) {
                mouse::put_pointer((place.x + place.width / 2, place.y + place.height / 2));
            }
        }
        done
    }

    /// Gives the keyboard to the window that the pointer came to, if it is still there.
    fn go_to_hovered(&mut self) {
        let Some(id) = self.over.take().filter(|_| self.drag.is_none() && !self.paused && !self.turning) else {
            return;
        };
        let is_there = placement::pointer().is_some_and(|at| mouse::under(at) == id);
        // The one under a scratchpad would have it go. And what is typed into Pop or Start is not for a tile.
        let wanted = self.world.current().under.as_ref().is_none_or(|under| !under.holds(id.raw()));
        let front = toplevel::foreground().map(toplevel::root_owner);
        let may = front.is_none_or(|front| front != id && (tasks::is_app(front) || Some(front) == state::desktop()));
        if !is_there || !wanted || !may || !self.world.in_sight(id.raw()) || mouse::is_in_menu() {
            return;
        }
        toplevel::force_to_front(id);
        if self.world.is_floating(id.raw()) {
            return;
        }
        // Windows puts it above all others, but floating ones are not to vanish behind what the pointer only passes.
        // Those that stay on top do so by themselves.
        let floats = |id: WindowId| {
            self.world.in_sight(id.raw())
                && self.world.is_floating(id.raw())
                && state::look(id).is_ok_and(|now| !now.topmost)
        };
        if self.world.all().any(|id| self.world.is_floating(id))
            && let Some(lowest) = tasks::switch_windows(None).into_iter().rfind(|window| floats(window.id))
        {
            state::put_behind(id, lowest.id);
        }
    }

    /// Does a command, or says why nothing came of it. What is done to a window is done to the one in `front`, and only if
    /// it is one of the world's: another could not be meant.
    fn run(&mut self, command: &Command, mut front: Option<WindowId>) -> Result<(), String> {
        self.handed = None;
        if self.turned || self.turning {
            front = self.world.focused().map(WindowId::from_raw);
        }
        let own = front.map(toplevel::root_owner).filter(|front| self.world.in_sight(front.raw()));
        if let Some(own) = own {
            self.world.focus(own.raw());
        }
        // Whatever else is asked for, it is not what the picture shows any more.
        let is_picture = self.overview.take().is_some();
        let was_sheet = self.close_sheet();
        let floating = self.floating();
        let mut floats_on = false;
        match command {
            Command::Focus(dir) => {
                // From another program's window, back to the tiles first.
                let go_on = own.is_some() || front == state::desktop() || self.world.focused().is_none();
                let hidden: Vec<Id> = self.world.hidden().map(|(id, _)| id).collect();
                let went = !go_on || self.world.focus_toward(*dir);
                if self.world.focused().is_some_and(|id| hidden.contains(&id)) {
                    // Once it is in view.
                    self.turned = true;
                } else {
                    self.bring_focused_to_front();
                }
                if !went {
                    return Err("there is no window or screen that way".into());
                }
            }
            Command::FocusFloating => {
                if !self.world.focus_floating() {
                    return Err("no other window floats on this workspace".into());
                }
                self.bring_focused_to_front();
            }
            Command::FocusUrgent => match self.all_urgent().last() {
                Some(id) => return self.bring(*id),
                None => {
                    show("No window asks for attention");
                    return Err("no window asks for attention".into());
                }
            },
            Command::Use(layout) => self.world.set_layout(*layout),
            Command::NextLayout => self.world.next_layout(),
            Command::Masters(more) => {
                if !self.world.change_masters(*more) {
                    return Err(match self.world.current().workspace.layout {
                        Layout::Master if *more => "every window is a large one already".into(),
                        Layout::Master => "one large window is the least".into(),
                        _ => NO_MASTER.into(),
                    });
                }
            }
            Command::Open(side) => {
                if !self.world.choose_next(*side) {
                    return Err(
                        "there is no tile with room for another window there, or the layout has one place only".into(),
                    );
                }
                self.chosen = true;
            }
            Command::Overview => {
                if is_picture {
                    self.bring_focused_to_front();
                } else {
                    self.open_overview();
                }
            }
            Command::Columns(more) => {
                if !self.world.change_columns(*more) {
                    return Err(match self.world.current().workspace.layout {
                        Layout::Scrolling if *more => "every column is in view already".into(),
                        Layout::Scrolling => "one column is the least".into(),
                        _ => "only the scrolling layout has columns; `layout.use scrolling` changes to it".into(),
                    });
                }
            }
            Command::Side(side) => {
                if !self.world.set_side(*side) {
                    return Err(NO_MASTER.into());
                }
            }
            Command::Show(name) => {
                self.world.show(&self.world.named(name));
                self.turn();
            }
            Command::Toggle(name) => {
                if !self.world.toggle(name) {
                    self.turn();
                    return Err(format!("workspace {name} is shown as any other already"));
                }
                self.turned = true;
                if self.world.is_covered() && self.world.focused().is_none() {
                    show(&format!("{name} is empty: what you open now goes there"));
                }
            }
            Command::NextWorkspace | Command::PreviousWorkspace => {
                if !self.world.show_next(*command == Command::NextWorkspace) {
                    return Err("this screen has no other workspace".into());
                }
                self.turn();
            }
            Command::LastWorkspace => {
                if !self.world.show_last() {
                    return Err("no other workspace was in use before".into());
                }
                self.turn();
            }
            Command::MoveWorkspace(dir) => {
                if !self.world.move_workspace(*dir) {
                    return Err("there is no screen that way".into());
                }
                self.turn();
            }
            Command::StartMode(name) => {
                // Its shortcut ends it too.
                if !self.end_mode().is_some_and(|ended| ended == *name) {
                    self.start_mode(name)?;
                }
            }
            Command::Shortcuts => {
                if !was_sheet {
                    self.open_sheet(front);
                }
            }
            // Escape, which closed it.
            Command::EndMode if was_sheet => {}
            Command::EndMode => return self.end_mode().map(drop).ok_or("no mode is on".into()),
            Command::Update => look_for_update("--ask"),
            Command::Pause => self.set_paused(!self.paused),
            Command::Quit => window::quit(),
            _ if own.is_none() => return Err("the window in front is none that Mochi Tiles arranges".into()),
            Command::Send(name) => {
                if self.world.send_to(&self.world.named(name)) {
                    self.turned = true;
                    show(&format!("Sent to workspace {name}"));
                }
            }
            Command::Take(name) => {
                let name = self.world.named(name);
                self.world.send_to(&name);
                self.world.show(&name);
                self.turn();
            }
            Command::Move(dir) => {
                if !self.world.shift(*dir) {
                    return Err("there is no window or screen that way".into());
                }
            }
            Command::Grow(dir) => {
                let (axis, by) = match dir {
                    Dir::Right => (Axis::Across, GROW),
                    Dir::Left => (Axis::Across, -GROW),
                    Dir::Down => (Axis::Down, GROW),
                    Dir::Up => (Axis::Down, -GROW),
                };
                let floats = self.world.focused().filter(|id| self.world.is_floating(*id));
                if let Some(id) = floats {
                    self.find_floating(id)?;
                }
                if !self.world.grow(axis, by) {
                    let says = "it shares no room with another window that way";
                    return Err(
                        if floats.is_some() { "it is as large or small as it can be that way" } else { says }.into()
                    );
                }
                if let Some(id) = floats {
                    self.keep_floating(id);
                }
            }
            Command::Group => {
                if !self.world.toggle_group() {
                    return Err("a window that floats cannot be in a group".into());
                }
            }
            Command::Join(dir) => {
                if !self.world.join(*dir) {
                    return Err("there is no tile that way to share".into());
                }
            }
            Command::LeaveGroup => {
                if !self.world.leave_group() {
                    return Err("the window shares its tile with no other".into());
                }
            }
            Command::NextTab(forward) => {
                if !self.world.next_tab(*forward) {
                    return Err("the window shares its tile with no other".into());
                }
                // Once it can be seen.
                self.turned = true;
            }
            Command::Float => floats_on = !self.world.toggle_floating(),
            Command::Pin => self.world.toggle_pinned(),
            Command::Fullscreen => self.world.toggle_fullscreen(),
            Command::Turn => {
                if !self.world.turn() {
                    return Err("the window is in no split that could be turned".into());
                }
            }
            // The one in front itself, which may be a dialog of the world's window.
            Command::Close => front.into_iter().for_each(toplevel::close),
        }
        self.note_floats(
            &floating,
            own.filter(|_| matches!(command, Command::Float | Command::Pin)).map(WindowId::raw),
        );
        if floats_on { Err("no tile is large enough for the window".into()) } else { Ok(()) }
    }

    fn start_mode(&mut self, name: &str) -> Result<(), String> {
        let mut keys = self.config.mode(name).ok_or(format!("there is no [mode.{name}] in tiles.toml"))?;
        let words = view::mode(name, &keys.iter().map(|(key, _)| key.to_string()).collect::<Vec<_>>());
        keys.push((ESCAPE, Command::EndMode));
        self.shortcuts.start_mode(keys, true);
        let screen = self.world.current().screen.clone();
        let overlay = self.show_mode(&words, &screen);
        self.mode = Some(Mode { name: name.into(), words, screen, _overlay: overlay });
        Ok(())
    }

    fn show_mode(&self, words: &[String; 3], screen: &Screen) -> Overlay {
        Overlay::words(words, screen, &self.theme.clone().unwrap_or_else(mochi_look::quick))
    }

    /// Tells what comes of an overlay that is opened now, and of no earlier one any more.
    fn choosing(&mut self) -> impl Fn(Choice) + Send + 'static {
        let now = Instant::now();
        self.pictured = now;
        let (choose, waker) = (self.choose.clone(), self.waker);
        move |choice| {
            let _ = choose.send((choice, now));
            waker.wake();
        }
    }

    /// The window in use keeps the keyboard: a shortcut pressed while the list is there does what it says, and closes it.
    fn open_sheet(&mut self, front: Option<WindowId>) {
        self.end_mode();
        let sections = sheet(&self.config, |key| self.shortcuts.is_taken(key));
        let theme = self.theme.clone().unwrap_or_else(mochi_look::quick);
        let closed = self.choosing();
        let overlay = Overlay::shortcuts(sections, &self.world.current().screen, &theme, closed);
        self.sheet = Some((overlay, front.map(toplevel::root_owner)));
        self.shortcuts.start_mode(vec![(ESCAPE, Command::EndMode)], false);
    }

    /// False when it was not on show.
    fn close_sheet(&mut self) -> bool {
        let was = self.sheet.take().is_some();
        if was {
            self.shortcuts.end_mode();
        }
        was
    }

    fn open_overview(&mut self) {
        let chosen = self.choosing();
        let theme = self.theme.clone().unwrap_or_else(mochi_look::quick);
        self.overview = Some(Overlay::workspaces(self.world.sights(), &self.world.current().screen, &theme, chosen));
    }

    /// Returns the name of the one that was on.
    fn end_mode(&mut self) -> Option<String> {
        self.sheet = None;
        self.shortcuts.end_mode();
        self.mode.take().map(|mode| mode.name)
    }

    /// Another workspace is shown: what is in use there comes to the front, once it is in sight.
    fn turn(&mut self) {
        self.turned = true;
        show(&format!("Workspace {}", self.world.used()));
    }

    fn floating(&self) -> HashSet<Id> {
        self.world.all().filter(|id| self.world.is_floating(*id)).collect()
    }

    /// Notes why windows float now that did not in `before`: the user wanted it of `by_hand`, others found no room.
    fn note_floats(&mut self, before: &HashSet<Id>, by_hand: Option<Id>) {
        let now = self.floating();
        for id in now.difference(before) {
            self.reasons.insert(*id, if by_hand == Some(*id) { Reason::ByHand } else { Reason::NoRoom });
        }
        if let Some(id) = by_hand.filter(|id| before.contains(id)) {
            self.reasons.insert(id, if now.contains(&id) { Reason::NoRoom } else { Reason::ByHand });
        }
    }

    /// Going on, every window goes to its place again.
    fn set_paused(&mut self, paused: bool) {
        self.paused = paused;
        self.end_mode();
        self.shortcuts.set_paused(paused);
        // The Mover may be about to ask a window once more.
        self.mover.arrange(Wanted { hidden: self.hidden(), ..Wanted::default() });
        self.settled.clear();
        self.strays.clear();
        show(if paused { "Mochi Tiles is paused" } else { "Mochi Tiles goes on" });
    }

    /// The windows of hidden workspaces, also of the virtual desktops that are not shown: covered with those already, they
    /// would all be in sight for a moment when theirs is.
    fn hidden(&self) -> Vec<Hide> {
        let of = |world: &World, away: bool| -> Vec<Hide> {
            world.hidden().map(|(id, name)| Hide { id, name: world.full(name), away }).collect()
        };
        let others = self.others.values().flat_map(|world| of(world, true));
        of(&self.world, false).into_iter().chain(others).collect()
    }

    /// The world of every virtual desktop.
    fn worlds(&mut self) -> impl Iterator<Item = &mut World> {
        std::iter::once(&mut self.world).chain(self.others.values_mut())
    }

    /// The windows that ask for attention, those of the desktop shown last.
    fn all_urgent(&self) -> Vec<Id> {
        let others = self.others.values().flat_map(World::urgent);
        others.chain(self.world.urgent()).copied().collect()
    }

    /// Turns to the world of the virtual desktop that Windows shows now, and forgets those that were closed.
    fn follow_desktop(&mut self) {
        let old = self.desktops.shown().to_string();
        if !self.desktops.refresh() {
            return;
        }
        let shown = self.desktops.shown().to_string();
        let old = self.desktops.known_as(&old).to_string();
        if shown != old {
            let next = self.others.remove(&shown).or_else(|| World::new(screens(&self.monitors), &self.config));
            let Some(next) = next else { return };
            self.others.insert(old, std::mem::replace(&mut self.world, next));
            // It may be a window of a hidden workspace that led here, by Flip or the taskbar.
            self.heard.activated.set(toplevel::foreground().map(|front| toplevel::root_owner(front).raw()));
            // What was to come to the front is on the desktop before.
            (self.turned, self.turning) = (false, false);
        }
        // Their windows went to the desktop beside, and are new there.
        let closed: Vec<World> =
            self.others.extract_if(|id, _| !self.desktops.has(id)).map(|(_, world)| world).collect();
        for id in closed.iter().flat_map(World::all) {
            self.forget(id);
        }
        self.look_at_all();
    }

    fn bring_focused_to_front(&self) {
        // On an empty screen the desktop has the keyboard, or keys would go on to the window before.
        if let Some(to) = self.world.focused().map(WindowId::from_raw).or_else(state::desktop) {
            toplevel::force_to_front(to);
        }
    }

    /// Has every window looked at: those there are, from the back as if they opened one after another, and those there
    /// were.
    fn look_at_all(&self) {
        let mut all: Vec<WindowId> = tasks::switch_windows(None).into_iter().rev().map(|window| window.id).collect();
        all.extend(self.world.all().map(WindowId::from_raw));
        self.heard.changed.borrow_mut().extend(all);
    }

    /// Gives the keyboard back when a window took it that opened a moment ago and is not to have it.
    fn keep_quiet(&mut self) {
        self.quiet.retain(|_, since| since.elapsed() < QUIET);
        let Some(front) = toplevel::foreground().map(toplevel::root_owner) else { return };
        if !self.quiet.contains_key(&front.raw()) {
            if !is_pop(front) {
                self.last_front = Some(front);
            }
            return;
        }
        if self.heard.activated.get() == Some(front.raw()) {
            self.heard.activated.set(None);
        }
        let before = self.last_front.filter(|before| state::look(*before).is_ok_and(|now| !now.minimised));
        if let Some(before) = before.or_else(state::desktop) {
            toplevel::force_to_front(before);
        }
    }

    /// Keeps the window that Flip or the taskbar asked for in front. When a switcher closes Windows brings back the window that was in
    /// use before it, at times after the one asked for came. A scratchpad would go again for that.
    fn keep_handed(&mut self) {
        let Some((id, _)) = self.handed.filter(|(_, since)| since.elapsed() < HANDOVER) else {
            self.handed = None;
            return;
        };
        let front = toplevel::foreground().map(toplevel::root_owner);
        let Some(front) = front.filter(|front| front.raw() != id && tasks::is_app(*front)) else { return };
        // The Mover has it come to the front in a moment. A click is the user's own choice.
        if self.turned || self.turning || !self.world.in_sight(id) || mouse::is_button_down() {
            return;
        }
        // Once only, so that whoever insists gets the other one.
        self.handed = None;
        if self.heard.activated.get() == Some(front.raw()) {
            self.heard.activated.set(None);
        }
        toplevel::force_to_front(WindowId::from_raw(id));
    }

    /// Hears the mouse as long as a window could be dragged. With `None` no window is.
    fn listen_to_mouse(&mut self, windows: Option<HashSet<Id>>, waker: Waker) {
        let wants = (self.config.mouse.drag.then(|| self.config.modifiers()), self.config.mouse.focus);
        let Some(windows) = windows.filter(|_| wants != (None, false)) else {
            self.mouse = None;
            self.drag = None;
            return;
        };
        if self.mouse.as_ref().is_none_or(|mouse| mouse.wants != wants) {
            self.mouse = None;
            // The new one does not know that a button is held, and would never say that it was let go.
            self.drag = None;
            let (tell, news) = mpsc::channel();
            let shared = OwnWindows::default();
            let watch = MouseWatch::start(wants.0, wants.1, shared.clone(), move |news| {
                let _ = tell.send(news);
                waker.wake();
            });
            match watch {
                Ok(watch) => self.mouse = Some(Mouse { wants, windows: shared, news, _watch: watch }),
                Err(error) => eprintln!("mochi-tiles: the mouse is not heard: {error}"),
            }
        }
        if let Some(mouse) = &self.mouse {
            *mouse.windows.lock().unwrap_or_else(PoisonError::into_inner) = windows;
        }
    }

    /// Has the window that is dragged follow the pointer. True when it was let go, and is to get its last place.
    fn follow_mouse(&mut self, window: Window) -> bool {
        let news: Vec<MouseNews> = self.mouse.iter().flat_map(|mouse| mouse.news.try_iter()).collect();
        let mut ended = false;
        for (nth, one) in news.iter().enumerate() {
            match *one {
                MouseNews::Start { id, resizes, at } => {
                    let start = placement::frame(id).filter(|_| self.world.in_sight(id.raw()));
                    let Some(start) = start.filter(|_| !self.world.is_fullscreen(id.raw())) else { continue };
                    self.world.focus(id.raw());
                    self.turned = true;
                    self.strays.remove(&id.raw());
                    self.drag = Some(Drag::new(&self.world, id.raw(), resizes, at, start));
                    ended = false;
                }
                // Only where the pointer is now counts.
                MouseNews::Move(_) if matches!(news.get(nth + 1), Some(MouseNews::Move(_))) => {}
                MouseNews::Over(id) => {
                    self.over = Some(id);
                    window.set_timer(HOVER, HOVER_MS);
                }
                MouseNews::Move(at) => {
                    if let Some(drag) = &mut self.drag {
                        drag.follow(&mut self.world, at);
                    }
                }
                MouseNews::End(at) => {
                    let floating = self.floating();
                    if let Some(drag) = &mut self.drag {
                        drag.end(&mut self.world, at);
                        ended = true;
                    }
                    if let Some(id) = self.drag.as_ref().map(|drag| drag.id).filter(|id| floating.contains(id)) {
                        self.keep_floating(id);
                    }
                    self.note_floats(&floating, None);
                }
            }
        }
        // It closed, or its workspace is hidden now.
        if self.drag.as_ref().is_some_and(|drag| !self.world.in_sight(drag.id)) {
            self.drag = None;
        }
        ended
    }

    /// Has the tiles beside a tile follow its edges while Windows resizes it for the user.
    fn follow_hold(&mut self) {
        if self.heard.just_held.take() {
            self.hold = None;
        }
        let held = self.heard.held.get().filter(|id| self.world.in_sight(*id) && !self.world.is_floating(*id));
        let held = held.filter(|id| !self.paused && !self.is_unsettled() && !self.world.is_fullscreen(*id));
        let Some(id) = held else {
            self.hold = None;
            return;
        };
        let window = WindowId::from_raw(id);
        let Some(now) = placement::frame(window) else { return };
        // Taken to an edge of the screen, or by the button that maximises. That does not count for a tile.
        if state::look(window).is_ok_and(|now| now.snapped || now.maximised) {
            return;
        }
        if self.hold.as_ref().is_none_or(|hold| hold.id != id) {
            let start = self.settled.get(&id).map_or(now, |(_, got)| *got);
            self.hold = Some(Hold::new(id, start));
        }
        let pointer = placement::pointer().filter(|_| !window::key_down(vk::SHIFT));
        // Once a window that was moved is let go, another size is not the user's: Snap put it into a zone.
        let let_go = self.heard.let_go.get();
        if let Some(hold) = self.hold.as_mut().filter(|hold| !let_go || !hold.moves()) {
            hold.follow(&mut self.world, now, pointer);
        }
    }

    /// Lights up where the tile that is moved would land.
    fn show_landing(&mut self) {
        let dragged = self.drag.as_ref().filter(|drag| drag.place.is_some()).map(|drag| drag.landing);
        let held = self.hold.as_ref().filter(|hold| hold.moves() && !self.heard.let_go.get()).map(|hold| hold.landing);
        let chosen = self.world.next_place().filter(|_| !self.paused);
        let Some(place) = dragged.or(held).or(chosen.map(Some)) else {
            self.landing = None;
            return;
        };
        if self.landing.is_none() {
            let screens = self.monitors.iter().map(|monitor| monitor.rect).reduce(|a, b| {
                let (x, y) = (a.x.min(b.x), a.y.min(b.y));
                Rect::new(x, y, a.right().max(b.right()) - x, a.bottom().max(b.bottom()) - y)
            });
            let theme = self.theme.clone().unwrap_or_else(mochi_look::quick);
            self.landing = screens.map(|screens| (Overlay::landing(screens, &theme), None));
        }
        let scale = |place: &Rect| {
            let on = self.monitors.iter().find(|monitor| monitor.rect.overlaps(place));
            on.map_or(1.0, |monitor| monitor.scale())
        };
        if let Some((overlay, shown)) = self.landing.as_mut().filter(|(_, shown)| *shown != place) {
            overlay.land(place.map(|place| (place, scale(&place))));
            *shown = place;
        }
    }

    /// Shows the tabs of the groups in sight.
    fn show_tabs(&mut self, window: Window) {
        let mut bars = if self.paused { Vec::new() } else { self.world.tabs() };
        let dragged = self.drag.as_ref().map(|drag| drag.id).or(self.heard.held.get());
        // What is dragged is not under its tabs.
        bars.retain(|bar| dragged != Some(bar.shown));
        *self.heard.tabbed.borrow_mut() = bars.iter().flat_map(|bar| bar.windows.iter().copied()).collect();
        // Kept while they are only out of sight: what draws them takes longer to make than they do.
        if !self.world.has_groups() || bars.is_empty() && self.tabs.is_none() {
            self.tabs = None;
            return;
        }
        let tab = |id: Id| (id, (AppWindow::of(WindowId::from_raw(id)).title, self.world.is_urgent(id)));
        let bar = |bar: tiles_core::world::Tabs| tabs::Bar {
            place: bar.place,
            scale: bar.scale,
            shown: bar.shown,
            tabs: bar.windows.into_iter().map(tab).collect(),
        };
        let bars = bars.into_iter().map(bar).collect();
        let theme = self.theme.clone().unwrap_or_else(mochi_look::quick);
        self.tabs = self.tabs.take().filter(|tabs| *tabs.theme() == theme);
        let tabs = match self.tabs.take() {
            Some(tabs) => Ok(tabs),
            None => Tabs::new(theme, self.press.clone(), window.waker()),
        };
        let front = toplevel::foreground().map(WindowId::raw);
        match tabs.and_then(|mut tabs| tabs.show(bars, front).map(|()| tabs)) {
            Ok(tabs) => self.tabs = Some(tabs),
            Err(error) => eprintln!("mochi-tiles: showing the tabs of a group: {error}"),
        }
    }

    /// Takes in all that was heard, and arranges the windows once for it.
    fn catch_up(&mut self, window: Window) {
        // While a window is dragged this runs for every step of the pointer, and mostly nothing else has happened. Reading the
        // desktops takes longer than all the rest then.
        let mut is_step = self.is_dragging()
            && !self.desktops_changed.load(Ordering::Acquire)
            && self.heard.changed.borrow().is_empty()
            && self.heard.activated.get().is_none();
        if !is_step {
            self.desktops_changed.store(false, Ordering::Release);
            self.follow_desktop();
        }
        let let_go = self.follow_mouse(window);
        self.follow_hold();
        self.show_landing();
        loop {
            let changed = std::mem::take(&mut *self.heard.changed.borrow_mut());
            let news: Vec<MoverNews> = self.news.try_iter().collect();
            self.theme = self.looks.try_iter().last().or(self.theme.take());
            // Only the last counts: it is what the file says now.
            let settings = self.changes.try_iter().last();
            let asked: Vec<(Request, Answer, Instant)> = self.asked.try_iter().collect();
            if changed.is_empty() && news.is_empty() && settings.is_none() && asked.is_empty() {
                break;
            }
            is_step = false;
            if let Some(settings) = settings {
                let daily = self.config.updates.daily;
                self.follow(settings);
                if self.config.updates.daily != daily {
                    look_daily(window, !daily);
                }
            }
            changed.into_iter().for_each(|id| self.look_at(id, window));
            for news in news {
                match news {
                    MoverNews::Settled { id, asked, got } => {
                        self.settled.insert(id, (asked, got));
                        // It takes more than it said when it was asked last. Only more: a program that changes its mind
                        // with every place would keep its neighbours moving.
                        if got.width > asked.width || got.height > asked.height {
                            self.ask_smallest(id, true);
                        }
                    }
                    // Of an earlier one while another is under way it says nothing.
                    MoverNews::Front(turn) => self.turning &= turn != self.turns,
                    MoverNews::Refused(id) => {
                        if let Some(place) = placement::frame(WindowId::from_raw(id)) {
                            self.world.float(id, place);
                            self.reasons.insert(id, Reason::Refused);
                        }
                    }
                }
            }
            for (ask, answer, _) in asked.into_iter().filter(|(.., since)| since.elapsed() < BUSY) {
                answer.send(match ask {
                    Request::Why => Ok(self.why()),
                    Request::State => Ok(self.status()),
                    Request::Watch(pid) => Watcher::new(pid).map(|watcher| {
                        self.watchers.push(watcher);
                        vec![("pid".into(), Json::Number(std::process::id().to_string()))]
                    }),
                    Request::Bring(id) => {
                        let done = self.bring(id);
                        self.handed = done.is_ok().then(|| (id, Instant::now()));
                        done.map(|()| Fields::new())
                    }
                    Request::Run(command) => self.run_for_another(&command).map(|()| Fields::new()),
                });
            }
        }
        for (choice, of) in self.choices.try_iter().collect::<Vec<_>>() {
            // Not of one that was closed meanwhile.
            if of < self.pictured || self.close_sheet() || self.overview.take().is_none() {
                continue;
            }
            match choice {
                Choice::Workspace(name) => {
                    self.world.show(&self.world.named(&name));
                    self.turned = true;
                }
                Choice::Window(id) => drop(self.bring(id)),
                Choice::Back => self.bring_focused_to_front(),
                Choice::Left => {}
            }
        }
        for press in self.presses.try_iter().collect::<Vec<_>>() {
            match press {
                Press::Tab(id) => drop(self.bring(id)),
                Press::Turn(id, forward) if self.world.in_sight(id) => {
                    self.world.focus(id);
                    self.turned |= self.world.next_tab(forward);
                }
                Press::Turn(..) => {}
            }
        }
        self.note_seated();
        self.keep_quiet();
        self.keep_handed();
        // Its program, or something else that finds hidden windows, brought it to the front.
        if let Some(id) = self.heard.activated.take()
            && !self.turning
            && !self.is_unsettled()
            && toplevel::foreground().map(toplevel::root_owner) == Some(WindowId::from_raw(id))
        {
            self.go_to_hidden(id);
        }
        let calling = std::mem::take(&mut *self.heard.calling.borrow_mut());
        calling.into_iter().for_each(|id| self.hear_call(id));
        // Heard of before Windows says so, or else windows would be put on a screen that is gone.
        if !self.changing && !is_same(&found::monitors(), &self.monitors) {
            self.screens_change(window);
        }
        self.arrange(window);
        if let_go {
            self.drag = None;
        }
        // One may have been chosen, or have its window now.
        self.show_landing();
        self.show_tabs(window);
        if std::mem::take(&mut self.chosen) {
            window.set_timer(CHOSEN, CHOSEN_MS);
        }
        // Of a drag only what comes of it is told, at its end.
        let is_step = is_step && self.is_dragging();
        if !self.changing && !is_step {
            self.memory.note(self.arrangement());
            self.bar.note(status::bar(&self.world, self.paused));
        }
        if !self.watchers.is_empty() && !is_step {
            let line = poke::reply_json(&Ok(self.status())).to_string();
            self.watchers.retain_mut(|watcher| watcher.note(&line));
        }
        // Noted while this thread was busy, when no message gets through.
        if !self.heard.changed.borrow().is_empty() {
            window.waker().wake();
        }
    }

    /// Whether the user drags a window, by any part of it or as Windows does it.
    fn is_dragging(&self) -> bool {
        self.drag.is_some() || self.hold.is_some()
    }

    /// A program asks for attention. The one in front has it, and one in sight can be seen to ask.
    fn hear_call(&mut self, id: Id) {
        let window = WindowId::from_raw(id);
        let is_front = toplevel::foreground().map(toplevel::root_owner) == Some(window);
        if is_front || !self.worlds().any(|world| world.call(id)) || self.paused {
            return;
        }
        let on = match self.world.workspace_of(id) {
            Some(_) if !self.world.is_out_of_view(id) && self.world.desks().iter().any(|desk| desk.shows(id)) => return,
            Some(own) => format!("workspace {}", self.world.full(&own.name)),
            None => "another desktop".into(),
        };
        let exe = tasks::identity(window).map(|identity| identity.exe).unwrap_or_default();
        show(&format!("{} asks for attention on {on}", found::name(&exe)));
    }

    /// Shows a window that is hidden with its workspace or out of view, and brings it to the front. False when it is neither.
    fn go_to_hidden(&mut self, id: Id) -> bool {
        let shown = self.world.current().workspace.name.clone();
        let went = self.world.show_window(id);
        if went && self.world.current().workspace.name != shown {
            self.turn();
        }
        self.turned |= went;
        went
    }

    /// Goes to a window, wherever it is.
    fn bring(&mut self, id: Id) -> Result<(), String> {
        self.handed = None;
        // It is asked for, also when it opened a moment ago and was to stay behind.
        self.quiet.remove(&id);
        if self.go_to_hidden(id) {
        } else if self.world.in_sight(id) {
            self.world.focus(id);
            if !toplevel::force_to_front(WindowId::from_raw(id)) {
                // Or the next command would hit another window, and nobody would know why.
                return Err("Windows did not let that window come to the front".into());
            }
        } else if self.world.holds(id) || self.others.values().any(|world| world.holds(id)) {
            // Minimised, or on another virtual desktop, which Windows shows then. Its workspace follows.
            toplevel::force_to_front(WindowId::from_raw(id));
        } else {
            return Err("that window is on no workspace".into());
        }
        Ok(())
    }

    /// The world in words, for the next start.
    fn arrangement(&self) -> String {
        let since = |id| self.reasons.get(id).copied();
        let mut kept: Vec<Kept> = self.kept.iter().map(|(id, kept)| Kept { since: since(id), ..*kept }).collect();
        kept.sort_by_key(|kept| kept.id);
        let mut worlds: Vec<(&str, &World)> = self.others.iter().map(|(id, world)| (id.as_str(), world)).collect();
        worlds.push((self.desktops.shown(), &self.world));
        worlds.sort_by_key(|(id, _)| *id);
        arrangement::write(&worlds, &kept)
    }

    fn forget(&mut self, id: Id) {
        self.kept.remove(&id);
        self.worlds().for_each(|world| world.close(id));
        self.settled.remove(&id);
        self.strays.remove(&id);
        self.reasons.remove(&id);
        self.swept.remove(&id);
        self.covered.remove(&id);
        self.quiet.remove(&id);
    }

    /// Goes by other settings. Windows for which they say the same as before stay as they are, whatever became of them.
    fn follow(&mut self, settings: Result<Config, String>) {
        let new = match settings {
            Ok(config) => config,
            Err(error) => {
                if self.mistake.as_ref() != Some(&error) {
                    eprintln!("mochi-tiles: {error}");
                    show(&error.replace(['\r', '\n'], " "));
                }
                self.mistake = Some(error);
                return;
            }
        };
        self.mistake = None;
        if new == self.config {
            return;
        }
        self.end_mode();
        let had = self.shortcuts.taken();
        self.shortcuts.replace(new.shortcuts());
        if had != self.shortcuts.taken() {
            show_taken(&self.shortcuts.taken());
        }
        self.worlds().for_each(|world| world.follow(&new));
        let old = std::mem::replace(&mut self.config, new);
        let all: Vec<Id> = self.worlds().flat_map(|world| world.all().collect::<Vec<_>>()).collect();
        let mut released = Vec::new();
        for id in all {
            let window = WindowId::from_raw(id);
            let Some([was, now]) = compare(window, &old, &self.config) else { continue };
            if !is_news(was, now) {
                // The rule may be in another line.
                if let Some(reason @ Reason::Rule(_)) = self.reasons.get_mut(&id) {
                    *reason = now.1;
                }
                continue;
            }
            // One that is minimised or on another desktop is new when it is seen again.
            if now.0 == Treat::Ignore || !self.world.holds(id) || self.world.is_minimised(id) {
                self.forget(id);
                if now.0 == Treat::Ignore {
                    released.push(id);
                }
                continue;
            }
            let mut reason = now.1;
            if now.0 == Treat::Tile {
                if !self.world.tile(id) {
                    reason = Reason::NoRoom;
                }
            } else if let Some(place) = placement::frame(window).filter(|_| !self.world.is_floating(id)) {
                self.world.float(id, place);
            }
            self.strays.remove(&id);
            self.reasons.insert(id, reason);
            self.kept.entry(id).and_modify(|kept| kept.said = now.0);
        }
        if !released.is_empty() {
            self.mover.release(released);
        }
        // Those that were left alone may be ours now.
        self.look_at_all();
    }

    /// What is on each workspace of the virtual desktop shown.
    fn status(&self) -> Fields {
        let front = toplevel::foreground().map(|front| toplevel::root_owner(front).raw());
        let focused = if self.turned || self.turning { self.world.focused() } else { front };
        let program = |id| {
            let identity = tasks::identity(WindowId::from_raw(id));
            found::name(&identity.map(|identity| identity.exe).unwrap_or_default())
        };
        let focused = focused.filter(|id| self.world.in_sight(*id));
        let mode = self.mode.as_ref().map(|mode| mode.name.as_str());
        status::status(&self.world, focused, self.paused, mode, program)
    }

    fn why(&self) -> Fields {
        let known = Known {
            config: &self.config,
            only: self.only.as_deref(),
            world: &self.world,
            desktops: &self.desktops,
            reasons: &self.reasons,
            got: &|id| self.settled.get(&id).map(|(_, got)| *got).filter(|_| !self.paused),
            covers_a_screen: &|id| {
                placement::frame(WindowId::from_raw(id)).is_some_and(|place| self.covers_a_screen(id, &place))
            },
        };
        let paused = self.paused.then(|| "Mochi Tiles is paused and moves nothing.".to_string());
        let mistake = self.mistake.as_ref().map(|error| format!("{error}\nThe settings before that are in use."));
        let taken = self.shortcuts.taken();
        let taken = (!taken.is_empty()).then(|| format!("Shortcuts another program has: {}", taken.join(", ")));
        let note: Vec<String> = paused.into_iter().chain(mistake).chain(taken).collect();
        why::answer(&known, (!note.is_empty()).then(|| note.join("\n")).as_deref())
    }

    /// Has only the world of the virtual desktop that a window is on know it. True when that is not the one shown, or all
    /// are.
    fn is_elsewhere(&mut self, window: WindowId) -> bool {
        let id = window.raw();
        let on = self.desktops.of(window);
        if let On::Other(desktop) = &on
            && let Some(world) = self.others.get(desktop).filter(|world| world.holds(id))
        {
            let minimised = state::look(window).is_ok_and(|now| now.minimised) && !world.is_minimised(id);
            if minimised && self.is_swept(world, id) {
                self.swept.insert(id);
            }
            return true;
        }
        if self.others.values().any(|world| world.holds(id)) || on != On::Shown && self.world.holds(id) {
            // Moved to another desktop. There it is new.
            self.forget(id);
            if on == On::All {
                self.mover.release(vec![id]);
            }
        }
        matches!(on, On::Other(_))
    }

    /// Tells the world what is true of a window now.
    fn look_at(&mut self, window: WindowId, own: Window) {
        let id = window.raw();
        if !AppWindow::of(window).title.is_empty() {
            self.heard.named.borrow_mut().insert(id);
        }
        let now = state::look(window);
        if now.is_ok() && self.is_elsewhere(window) {
            return;
        }
        let covered = self.covered.remove(&id);
        if self.world.holds(id) {
            match now {
                Ok(now) if now.minimised => {
                    if !self.world.is_minimised(id) && self.is_swept(&self.world, id) {
                        self.swept.insert(id);
                    } else {
                        self.world.minimise(id);
                    }
                }
                Ok(_) if tasks::is_app(window) || is_marked(window) => {
                    self.swept.remove(&id);
                    if !tasks::is_app(window) && covered.is_none() {
                        // A hidden window whose program is just taking it down is marked still. Nothing is heard when it is gone.
                        self.covered.insert(id, Instant::now());
                        own.set_timer(COVERED, COVERED_MS);
                    }
                    // Programs say something else while they start than later on.
                    self.ask_smallest(id, false);
                    if self.world.is_minimised(id)
                        && let Some(place) = placement::frame(window)
                    {
                        let hidden = self.world.desks().iter().all(|desk| !desk.shows(id));
                        if self.world.open(id, "", place, false) {
                            self.reasons.insert(id, Reason::NoRoom);
                        }
                        if hidden {
                            self.turn();
                        }
                    }
                }
                // Its desktop is about to go, or its program put it to sleep.
                Ok(now)
                    if now.visible
                        && !is_in_sight(window)
                        && covered.is_none_or(|since| since.elapsed() < COVERED_FOR) =>
                {
                    self.covered.insert(id, covered.unwrap_or_else(Instant::now));
                    own.set_timer(COVERED, COVERED_MS);
                }
                _ => {
                    self.forget(id);
                    self.heard.named.borrow_mut().remove(&id);
                }
            }
            return;
        }
        if now.is_err() {
            self.forget(id);
            self.taken.remove(&id);
            self.heard.named.borrow_mut().remove(&id);
            return;
        }
        let Some(found) = examine(window, &self.config, self.only.as_deref(), &self.desktops) else { return };
        if found.treat == Treat::Ignore {
            if self.taken.remove(&id) {
                // It was tiled before its program hid it for a while.
                self.mover.release(vec![id]);
            }
            return;
        }
        self.taken.insert(id);
        let on = monitors::of_window(window).map(|monitor| monitor.name).unwrap_or_default();
        self.ask_smallest(id, false);
        let how = if self.starting { found::at_start(&found.opening) } else { found.opening };
        if how.quiet && !self.starting {
            self.quiet.insert(id, Instant::now());
        }
        let shown = self.world.current().workspace.name.clone();
        let no_room = self.world.open_as(id, &on, found.place, found.treat == Treat::Float, &how);
        if self.world.current().workspace.name != shown && how.workspace.is_some() {
            self.turn();
        }
        self.reasons.insert(id, if no_room { Reason::NoRoom } else { found.reason });
        // Without knowing whose it is, it could be taken for another one later.
        if let Some((pid, started)) = owner(window) {
            self.kept.insert(id, Kept { id, pid, started, said: found.treat, since: None });
        }
    }

    /// Tells the world the smallest size a window takes, with `more` only when that is more than it knew.
    fn ask_smallest(&mut self, id: Id, more: bool) {
        // One that hangs does not say, and keeps what it said before.
        let Some(size) = limits::smallest(WindowId::from_raw(id)) else { return };
        let known = self.world.smallest(id);
        let size = if more { (size.0.max(known.0), size.1.max(known.1)) } else { size };
        self.world.set_smallest(id, size);
    }

    /// Looks at the windows that moved and are still again: the user or their program did it, or the Mover.
    fn look_at_moved(&mut self, window: Window) {
        let held = self.heard.held.get().filter(|_| !self.heard.let_go.get());
        let mut still = Vec::new();
        self.heard.moved.borrow_mut().retain(|id, at| {
            // The end of the drag starts this again.
            if held == Some(*id) {
                return false;
            }
            let moving = at.elapsed() < STILL;
            if !moving {
                still.push(*id);
            }
            moving
        });
        if self.heard.moved.borrow().is_empty() {
            window.kill_timer(LOOK);
        }
        if still.is_empty() {
            return;
        }
        for id in still {
            let by_user = self.heard.held.get() == Some(id);
            if by_user {
                self.heard.held.set(None);
            }
            self.look_at_place(id, by_user);
        }
        self.catch_up(window);
    }

    fn look_at_place(&mut self, id: Id, by_user: bool) {
        let window = WindowId::from_raw(id);
        let (Ok(now), Some(place)) = (state::look(window), placement::frame(window)) else { return };
        let dragged = self.drag.as_ref().is_some_and(|drag| drag.id == id);
        if dragged || now.minimised || !self.world.in_sight(id) || self.is_unsettled() && !by_user {
            return;
        }
        let whole = self.world.is_fullscreen(id);
        if self.world.is_floating(id) && !whole && !now.maximised {
            let was = self.world.places().into_iter().find(|(other, _)| *other == id);
            if by_user && was.is_some_and(|(_, was)| !state::near(&was, &place)) {
                self.keep_floating(id);
            }
            self.world.moved(id, place);
            return;
        }
        if self.paused {
            return;
        }
        // While the Mover is at it, its news come first.
        let Some((asked, got)) = self.settled.get(&id).copied() else { return };
        let wanted = self.world.places().into_iter().find(|(other, _)| *other == id).map(|(_, place)| place);
        // One that has the whole screen here covers all of a screen without a taskbar.
        let covers = !whole && self.covers_a_screen(id, &place);
        if wanted != Some(asked) || state::near(&place, &got) || covers {
            return;
        }
        // Dragged by its title and not snapped: it goes to what it was let go over, or back.
        let same_size = (place.width - got.width).abs() <= 2 && (place.height - got.height).abs() <= 2;
        let at =
            self.heard.let_go_at.get().filter(|_| by_user && same_size && !now.snapped && !now.maximised && !whole);
        if at.is_some_and(|at| self.world.drop_at(id, at)) {
            return;
        }
        // Moved over by hand, with Win+Shift and an arrow, or by its program.
        if let Some(screen) = self.other_screen(window) {
            let floating = self.floating();
            self.world.take_to(id, &screen);
            self.note_floats(&floating, None);
            return;
        }
        if now.maximised || whole {
            // The button that maximises gives the whole screen, and takes it back.
            self.world.set_fullscreen(id, now.maximised);
        } else if !by_user {
            let (count, last) = self.strays.get(&id).copied().unwrap_or((0, Instant::now()));
            let count = if last.elapsed() < STRAY { count + 1 } else { 1 };
            self.strays.insert(id, (count, Instant::now()));
            if count > STRAYS {
                self.world.float(id, place);
                self.reasons.insert(id, Reason::Strayed);
            }
        }
    }

    /// Before a floating window gets another size from here: has the world know where it is, if somebody else moved it since. Says why
    /// when it cannot be resized.
    fn find_floating(&mut self, id: Id) -> Result<(), String> {
        let window = WindowId::from_raw(id);
        if !limits::is_resizable(window) {
            return Err("this window has a fixed size".into());
        }
        if state::look(window).is_ok_and(|now| now.maximised) {
            return Err("it is maximised".into());
        }
        self.ask_smallest(id, false);
        let known = self.world.places().into_iter().find(|(other, _)| *other == id).map(|(_, place)| place);
        // While the Mover still takes it there, as when a key is held, what the world has is newer.
        let is_there = self.settled.get(&id).is_none_or(|(asked, _)| Some(*asked) == known);
        if is_there && let Some(now) = placement::frame(window).filter(|now| Some(*now) != known) {
            self.world.moved(id, now);
        }
        // What is heard of the step before must not hold up this one.
        self.heard.moved.borrow_mut().remove(&id);
        Ok(())
    }

    /// The user gave a floating window its place, which it keeps from now on.
    fn keep_floating(&mut self, id: Id) {
        self.world.stay_floating(id);
        if let Some(reason) = self.reasons.get_mut(&id).filter(|reason| **reason == Reason::NoRoom) {
            *reason = Reason::ByHand;
        }
    }

    /// Those that found no room before may have a tile now, for the reason that any other has one.
    fn note_seated(&mut self) {
        let mut waited: Vec<Id> = Vec::new();
        waited.extend(self.reasons.iter().filter(|(_, reason)| **reason == Reason::NoRoom).map(|(id, _)| *id));
        for id in waited {
            let has_tile = self.worlds().any(|world| world.workspace_of(id).is_some_and(|on| !on.is_floating(id)));
            if has_tile && let Some([(_, reason), _]) = compare(WindowId::from_raw(id), &self.config, &self.config) {
                self.reasons.insert(id, reason);
            }
        }
    }

    /// The screen a window is on now, if that is another than the world has it on. None while the screens themselves change,
    /// when Windows moves windows about.
    fn other_screen(&self, window: WindowId) -> Option<String> {
        let on = monitors::of_window(window)?.name;
        let known = self.world.desks().iter().find(|desk| desk.shows(window.raw()))?;
        (known.screen.name != on && is_same(&found::monitors(), &self.monitors)).then_some(on)
    }

    /// Whether a floating window is somewhere else than it was brought to. That is where it belongs then, which the world
    /// learns once it is still.
    fn is_astray(&self, id: Id, wanted: &Rect) -> bool {
        let moved = || {
            let settled = self.settled.get(&id).filter(|(asked, _)| asked == wanted);
            let now = placement::frame(WindowId::from_raw(id));
            settled.zip(now).is_some_and(|((_, got), now)| !state::near(got, &now))
        };
        self.world.is_floating(id)
            && !self.is_unsettled()
            && !self.world.is_fullscreen(id)
            && (self.heard.moved.borrow().contains_key(&id) || moved())
    }

    /// Windows shows windows to pick for the other half when one was snapped. For a tile, which goes back at once, there is
    /// no other half. The picker comes a moment later, when the tile is back already.
    fn close_picker(&mut self, places: &[(Id, Rect)]) {
        let snapped = |id: Id| state::look(WindowId::from_raw(id)).is_ok_and(|now| now.snapped);
        let tiles = places.iter().map(|(id, _)| *id).filter(|id| !self.world.is_floating(*id));
        let now: HashSet<Id> = tiles.filter(|id| snapped(*id)).collect();
        // Only when it happens: one that lies where it was snapped to stays snapped, and Alt+Tab looks like that picker.
        let own = now.difference(&self.snapped).next().copied();
        self.snapped = now;
        self.unsnapped = own.map(|id| (id, Instant::now())).or(self.unsnapped);
        let Some((id, _)) = self.unsnapped.filter(|(_, since)| since.elapsed() < PICKER) else { return };
        if toplevel::foreground().is_some_and(|front| AppWindow::of(front).class == "XamlExplorerHostIslandWindow") {
            self.unsnapped = None;
            toplevel::force_to_front(WindowId::from_raw(id));
        }
    }

    /// Whether a window covers a whole screen, taskbar and all, and was not put there: a video or a game. Such a one is
    /// left alone.
    fn covers_a_screen(&self, id: Id, place: &Rect) -> bool {
        why::covers_a_screen(&self.monitors, place)
            && !self.settled.get(&id).is_some_and(|(_, got)| state::near(got, place))
            && !state::look(WindowId::from_raw(id)).is_ok_and(|now| now.maximised)
    }

    /// Hands the places that follow from the world to the Mover.
    fn arrange(&mut self, window: Window) {
        if self.changing {
            return;
        }
        let front = toplevel::foreground();
        let pop = front.is_some_and(is_pop);
        self.shortcuts.set_pop(pop);
        if pop {
            // It is typed into.
            self.end_mode();
        }
        let mut front = front.map(toplevel::root_owner);
        // Somebody went on to another window.
        if let (Some((_, of)), Some(front)) = (&self.sheet, front)
            && *of != Some(front)
            && tasks::is_app(front)
        {
            self.close_sheet();
        }
        if self.turned || self.turning {
            front = self.world.focused().map(WindowId::from_raw);
        }
        if let Some(front) = front.filter(|front| !self.quiet.contains_key(&front.raw())) {
            self.world.focus(front.raw());
        }
        let screen = &self.world.current().screen;
        if let Some(mode) = self.mode.as_ref().filter(|mode| mode.screen != *screen) {
            let overlay = self.show_mode(&mode.words, screen);
            self.mode = self.mode.take().map(|mode| Mode { screen: screen.clone(), _overlay: overlay, ..mode });
        }
        *self.heard.urgent.borrow_mut() = self.all_urgent();
        let mut places = self.world.places();
        *self.heard.known.borrow_mut() = places.iter().map(|(id, _)| *id).collect();

        let hidden = self.hidden();
        let focused = self.world.focused().map_or(Front::Desktop, Front::Window);
        let to_front = std::mem::take(&mut self.turned).then_some(focused);
        self.turning |= to_front.is_some();
        self.turns += u64::from(to_front.is_some());
        if self.paused {
            self.listen_to_mouse(None, window.waker());
            // Whoever goes to a hidden window, by the taskbar or Flip, gets it nevertheless.
            return self.mover.arrange(Wanted { hidden, front: to_front, turn: self.turns, ..Wanted::default() });
        }
        // A game or video in front has its screen for itself.
        let alone = front
            .filter(|front| !self.world.holds(front.raw()) || self.world.in_sight(front.raw()))
            .and_then(|front| Some((front, placement::frame(front)?)))
            .filter(|(front, place)| self.covers_a_screen(front.raw(), place))
            .and_then(|(front, _)| Some((front.raw(), monitors::of_window(front)?)))
            .filter(|(_, monitor)| appbar::fullscreen_on(monitor.rect));
        let game = self.games.is_one(alone.as_ref().map(|(front, _)| *front)) && !self.config.games.shortcuts;
        if self.shortcuts.set_game(game) && game {
            self.end_mode();
        }
        let alone = alone.map(|(_, monitor)| monitor);
        let alone = alone.and_then(|monitor| self.world.desks().iter().find(|desk| desk.screen.name == monitor.name));
        // One that is moved is where the pointer takes it.
        let dragged = self.drag.as_ref().map(|drag| (drag.id, drag.place));
        for (_, place) in places.iter_mut().filter(|(id, _)| dragged.is_some_and(|(dragged, _)| dragged == *id)) {
            *place = dragged.and_then(|(_, place)| place).unwrap_or(*place);
        }
        let may_drag = || places.iter().map(|(id, _)| *id).filter(|id| !self.world.is_fullscreen(*id)).collect();
        // Beside a game or a video, which may need every movement of the mouse at once, there is no hook.
        let may_drag = alone.is_none().then(may_drag);
        let held = self.heard.held.get();
        places.retain(|(id, place)| {
            if dragged.is_some_and(|(dragged, _)| dragged == *id) {
                return true;
            }
            held != Some(*id)
                && !self.is_astray(*id, place)
                && !alone.is_some_and(|desk| desk.shows(*id))
                && !placement::frame(WindowId::from_raw(*id)).is_some_and(|place| self.covers_a_screen(*id, &place))
        });
        self.listen_to_mouse(may_drag, window.waker());
        self.close_picker(&places);
        // What follows the pointer is where that is at once, and so is what makes room for it.
        let may_glide = self.config.motion.windows
            && self.theme.as_ref().is_some_and(|theme| theme.motion)
            && self.drag.is_none()
            && held.is_none();
        let places = places.into_iter().filter_map(|(id, tile)| {
            let desk = self.world.desks().iter().find(|desk| desk.shows(id))?;
            let (smallest, restore) = (self.world.smallest(id), self.swept.contains(&id));
            // The tabs of a group do not glide along.
            let glides = may_glide && self.world.group_of(id).is_none();
            Some(Place { id, tile, smallest, screen: desk.screen.work, restore, glides })
        });
        let places = places.collect();
        let own = front.map(WindowId::raw);
        let bare: Vec<Id> = self.others.values().chain([&self.world]).flat_map(World::bare).collect();
        let border = |id: Id, borders: Borders| match own {
            _ if bare.contains(&id) => (id, Border::Gone),
            Some(own) if own == id => (id, Border::Colour(borders.in_use)),
            _ => (id, Border::Colour(borders.other)),
        };
        // Those of other desktops too, or they would change colour when theirs is shown.
        let others = || self.others.values().flat_map(|world| world.places()).map(|(id, _)| id);
        let known = self.heard.known.borrow();
        let borders = |borders| known.iter().copied().chain(others()).map(|id| border(id, borders)).collect();
        let borders = self.theme.as_ref().map(|theme| borders(Borders::of(&theme.palette))).unwrap_or_default();
        // Its other windows may be behind those of the workspace under it.
        let over = to_front.is_some() && self.world.is_covered();
        let pinned = self.others.values().chain([&self.world]).flat_map(World::pinned_floating).collect();
        let above = if over { self.world.current().workspace.recent().to_vec() } else { Vec::new() };
        self.mover.arrange(Wanted { places, borders, hidden, front: to_front, turn: self.turns, above, pinned });
    }
}

/// Whether a window is Mochi's launcher, which is known by its title only.
fn is_pop(window: WindowId) -> bool {
    AppWindow::of(window).title == "Mochi Pop"
}

/// Whether they are the same screens in the same places. The room that the taskbar and Mochi's Bar leave may differ.
fn is_same(a: &[Monitor], b: &[Monitor]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (&a.name, a.rect) == (&b.name, b.rect))
}

#[cfg(test)]
mod tests {
    use mochi_glaze::Scheme;

    use super::*;

    #[test]
    fn borders_are_opaque_and_the_one_in_use_stands_out() {
        for scheme in [Scheme::Dark, Scheme::Light] {
            let palette = mochi_look::sample(scheme).palette;
            let Borders { in_use, other } = Borders::of(&palette);
            assert_eq!(in_use, [palette.accent.r, palette.accent.g, palette.accent.b]);
            let other = mochi_glaze::Rgba::rgb(other[0], other[1], other[2]);
            let far = |colour: mochi_glaze::Rgba| colour.contrast(other);
            assert!(far(palette.surface) > 1.1 && far(palette.accent) > far(palette.surface), "{scheme:?} {other:?}");
        }
    }
}
