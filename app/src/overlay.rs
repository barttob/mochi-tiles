//! What is drawn over the screens: that a mode is on, where a dragged tile would land, and the tabs of groups. Drawing takes a graphics device: 20 to 60 MB that
//! Windows does not give back, and longer to make than a shortcut may take. So a process of its own draws, and is gone with what
//! it shows.

use std::cell::{Cell, OnceCell, RefCell};
use std::io::{BufRead as _, Write as _};
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::thread;

use mochi_core::geometry::Rect;
use mochi_core::json::{self, Json};
use mochi_core::poke;
use mochi_glaze::{Rgba, Theme};
use mochi_windows::composition::{Compositor, Fill, Layer, Panel};
use mochi_windows::paint::{Painter, Surface};
use mochi_windows::toplevel::WindowId;
use mochi_windows::window::{self, MouseButton, Window, WindowEvent, WindowKind, WindowSpec};
use tiles_core::Id;
use tiles_core::world::Screen;
use tiles_windows::state;

use crate::view;

/// From the bottom of the screen, and how far it slides, DIPs.
const ABOVE: f32 = 40.0;
const SLIDE: f32 = 8.0;
const FADE_MS: u32 = 120;
const FADED: usize = 1;
/// How much of what is under it a landing place hides, as with Mochi's Snap.
const ZONE: u8 = 120;

/// On show until it is dropped.
pub struct Overlay {
    lines: Sender<String>,
}

/// What an overlay is for.
#[derive(Clone, Debug, PartialEq)]
enum Shows {
    /// Words at the bottom of the part of a screen where windows may be.
    Words { words: [String; 3], work: Rect, scale: f32 },
    /// Places on all screens, told one after another.
    Landing { screens: Rect },
    /// The tabs of groups, told one after another.
    Tabs,
}

/// The tabs of one group.
#[derive(Clone, Debug, PartialEq)]
pub struct Bar {
    pub place: Rect,
    pub scale: f32,
    /// The window whose tab is shown. The tabs are right behind it, so that whatever covers it covers them.
    pub shown: Id,
    pub tabs: Vec<(Id, view::Tab)>,
}

/// What the user does with the tabs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    /// Goes to that window.
    Tab(Id),
    /// Turned the wheel over the group of that window: on to the next tab, or to the one before.
    Turn(Id, bool),
}

impl Overlay {
    /// Never waits. What fails is said in the terminal: the mode works without being shown.
    pub fn words(words: &[String; 3], screen: &Screen, theme: &Theme) -> Self {
        Self::start(&Shows::Words { words: words.clone(), work: screen.work, scale: screen.scale }, theme, |_| {})
    }

    /// Shows nothing until `land` is called. `screens` is what all of them cover together.
    pub fn landing(screens: Rect, theme: &Theme) -> Self {
        Self::start(&Shows::Landing { screens }, theme, |_| {})
    }

    /// Shows nothing until `bars` is called.
    pub fn tabs(theme: &Theme, pressed: impl Fn(Press) + Send + 'static) -> Self {
        Self::start(&Shows::Tabs, theme, pressed)
    }

    /// Shows these, and no others any more. Never waits. Told again, they go right behind their windows once more.
    pub fn bars(&self, bars: &[Bar]) {
        let _ = self.lines.send(Json::Array(bars.iter().map(bar_json).collect()).to_string());
    }

    /// Lights up this place, and no other any more; `scale` is its screen's. Never waits.
    pub fn land(&self, place: Option<(Rect, f32)>) {
        let line = place
            .map_or(String::new(), |(Rect { x, y, width, height }, scale)| format!("{x} {y} {width} {height} {scale}"));
        let _ = self.lines.send(line);
    }

    fn start(shows: &Shows, theme: &Theme, pressed: impl Fn(Press) + Send + 'static) -> Self {
        let first = told(shows, theme).to_string();
        let (lines, more) = mpsc::channel::<String>();
        let run = move || {
            // It ends when this end of the pipe closes, also when this process is ended by force.
            if let Err(error) = tell(&first, &more, pressed) {
                eprintln!("mochi-tiles: showing something over the screen: {error}");
            }
        };
        let _ = thread::Builder::new().name("tiles-overlay".into()).spawn(run);
        Self { lines }
    }
}

fn tell(first: &str, more: &Receiver<String>, pressed: impl Fn(Press) + Send + 'static) -> std::io::Result<()> {
    let mut overlay = Command::new(std::env::current_exe()?);
    let mut child = overlay.arg("overlay").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn()?;
    if let Some(out) = child.stdout.take() {
        let read = move || {
            let lines = std::io::BufReader::new(out).lines().map_while(Result::ok);
            lines.filter_map(|line| press_of(&line)).for_each(pressed);
        };
        thread::Builder::new().name("tiles-pressed".into()).spawn(read)?;
    }
    let Some(mut to) = child.stdin.take() else { return Ok(()) };
    writeln!(to, "{first}")?;
    while let Ok(line) = more.recv() {
        // Only where it would land now counts.
        writeln!(to, "{}", more.try_iter().last().unwrap_or(line))?;
    }
    Ok(())
}

/// What the other process is told first: also the colours, since those of the wallpaper take a while to find out.
fn told(shows: &Shows, theme: &Theme) -> Json {
    fn number(value: impl ToString) -> Json {
        Json::Number(value.to_string())
    }
    let (words, Rect { x, y, width, height }, scale) = match shows {
        Shows::Words { words, work, scale } => (words.as_slice(), *work, *scale),
        Shows::Landing { screens } => (&[][..], *screens, 1.0),
        Shows::Tabs => (&[][..], Rect::default(), 1.0),
    };
    let mut theme = theme.clone();
    let wash = theme.wash.is_some();
    let bits = |colour: &mut Rgba| number(u32::from_be_bytes([colour.r, colour.g, colour.b, colour.a]));
    let colours = colours(&mut theme).into_iter().map(bits).collect();
    poke::object([
        ("words", Json::Array(words.iter().map(|word| poke::text(word)).collect())),
        ("area", Json::Array([x, y, width, height].map(number).into())),
        ("tabs", Json::Bool(*shows == Shows::Tabs)),
        ("scale", number(scale)),
        ("radius", number(theme.radius)),
        ("motion", Json::Bool(theme.motion)),
        ("wash", Json::Bool(wash)),
        ("colours", Json::Array(colours)),
    ])
}

/// The other way round. Fonts and sizes come from the settings.
fn heard(line: &str) -> Option<(Shows, Theme)> {
    let told = json::parse(line)?;
    let items = |key: &str| told.get(key).map(Json::items).unwrap_or_default();
    let number = |json: &Json| match json {
        Json::Number(text) => text.parse::<f64>().ok(),
        _ => None,
    };
    let words: Vec<String> = items("words").iter().filter_map(|word| word.as_str().map(str::to_string)).collect();
    let area: Vec<i32> = items("area").iter().filter_map(|side| Some(number(side)? as i32)).collect();
    let [x, y, width, height] = area[..] else { return None };
    let area = Rect::new(x, y, width, height);
    let is = |key: &str| told.get(key) == Some(&Json::Bool(true));
    let mut theme = mochi_look::quick();
    theme.radius = number(told.get("radius")?)? as f32;
    theme.motion = is("motion");
    theme.wash = is("wash").then_some([Rgba::rgb(0, 0, 0); 2]);
    for (colour, bits) in colours(&mut theme).into_iter().zip(items("colours")) {
        let [r, g, b, a] = (number(bits)? as u32).to_be_bytes();
        *colour = Rgba { r, g, b, a };
    }
    let shows = if is("tabs") {
        Shows::Tabs
    } else if words.is_empty() {
        Shows::Landing { screens: area }
    } else {
        Shows::Words { words: words.try_into().ok()?, work: area, scale: number(told.get("scale")?)? as f32 }
    };
    Some((shows, theme))
}

/// A line of `Overlay::land`; None when nothing is to be lit.
fn place_of(line: &str) -> Option<(Rect, f32)> {
    let numbers: Vec<f32> = line.split_whitespace().filter_map(|word| word.parse().ok()).collect();
    let [x, y, width, height, scale] = numbers[..] else { return None };
    Some((Rect::new(x as i32, y as i32, width as i32, height as i32), scale))
}

/// Those that the overlay is drawn with.
fn colours(theme: &mut Theme) -> Vec<&mut Rgba> {
    let p = &mut theme.palette;
    let own = [&mut p.surface, &mut p.text, &mut p.text_muted, &mut p.accent, &mut p.border];
    own.into_iter().chain(theme.wash.iter_mut().flatten()).collect()
}

/// The overlay role: shows what an `Overlay` writes to its input, until that is closed.
pub fn role() -> Result<(), String> {
    let mut line = String::new();
    std::io::stdin().lock().read_line(&mut line).map_err(|error| error.to_string())?;
    let done = match heard(&line).ok_or("overlay is for Mochi Tiles itself to start")? {
        (Shows::Words { words, work, scale }, theme) => show_words(&words, work, scale, &theme),
        (Shows::Landing { screens }, theme) => show_landing(screens, &theme),
        (Shows::Tabs, theme) => show_tabs(theme),
    };
    done.map_err(|error| error.to_string())
}

fn show_words(words: &[String; 3], work: Rect, s: f32, theme: &Theme) -> mochi_windows::Result<()> {
    let compositor = Compositor::for_current_thread()?;
    let painter = Painter::new(&compositor)?;
    let widest = work.width as f32 / s - 2.0 * ABOVE;
    let (ops, width, height) = view::pill(words, widest, theme, painter.measurer());
    let (w, h) = ((width * s).ceil() as i32, (height * s).ceil() as i32);
    let rect = Rect {
        x: work.x + (work.width - w) / 2,
        y: work.bottom() - h - (ABOVE * s).round() as i32,
        width: w,
        height: h,
    };

    let shown: Rc<OnceCell<Layer>> = Rc::default();
    let layer = shown.clone();
    let motion = theme.motion;
    let spec = WindowSpec { title: "Mochi Tiles mode", kind: WindowKind::Overlay, rect };
    let window = Window::create(&spec, move |window, event| match event {
        WindowEvent::Wake => {
            let fades = motion && layer.get().is_some_and(|layer| layer.conceal(SLIDE * s, FADE_MS).is_ok());
            if fades { window.set_timer(FADED, FADE_MS + 40) } else { window::quit() }
        }
        WindowEvent::Timer(FADED) => window::quit(),
        _ => {}
    })?;
    let made = (|| {
        window.set_click_through();
        let layer = Layer::attach(&compositor, &window)?;
        layer.add_panel(0.0, 0.0, w as f32, h as f32, theme.radius * s, Fill::panel(theme, s))?;
        let surface = painter.surface(w.max(1) as u32, h.max(1) as u32)?;
        painter.draw(&surface, &ops, s)?;
        layer.add_surface(&surface, 0.0, 0.0)?;
        if motion {
            layer.reveal(SLIDE * s, theme.springs.open)?;
        }
        Ok((layer, surface))
    })();
    let done = made.map(|(layer, _surface)| {
        let _ = shown.set(layer);
        // Nothing more comes; it ends when the mode does.
        if listen(&window).is_some() {
            window.show();
            window::run_message_loop();
        }
    });
    window.destroy();
    done
}

/// Has the window woken for each line of the input, and once more when that is closed, which `recv` then says too.
fn listen(window: &Window) -> Option<Receiver<String>> {
    let (tell, lines) = mpsc::channel();
    let waker = window.waker();
    let read = move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            let _ = tell.send(line);
            waker.wake();
        }
        drop(tell);
        waker.wake();
    };
    thread::Builder::new().name("tiles-overlay".into()).spawn(read).ok()?;
    Some(lines)
}

/// One window over all screens, in which only the place moves: moving a window would show it at two places for a frame.
fn show_landing(screens: Rect, theme: &Theme) -> mochi_windows::Result<()> {
    let compositor = Compositor::for_current_thread()?;
    let spec = WindowSpec { title: "Mochi Tiles landing", kind: WindowKind::Overlay, rect: screens };
    let work: Rc<OnceCell<Landing>> = Rc::default();
    let shown = work.clone();
    let window = Window::create(&spec, move |_, event| {
        if let (WindowEvent::Wake, Some(landing)) = (event, shown.get()) {
            landing.follow();
        }
    })?;
    window.set_click_through();
    let done = Layer::attach(&compositor, &window).map(|layer| {
        if let Some(lines) = listen(&window) {
            let fill = Fill::Solid(theme.palette.accent.with_alpha(ZONE));
            let landing = Landing { layer, lines, screens, fill, radius: theme.radius, panel: Cell::default() };
            // What came before is waiting in the lines.
            landing.follow();
            let _ = work.set(landing);
            window.show();
            window::run_message_loop();
        }
    });
    window.destroy();
    done
}

struct Landing {
    layer: Layer,
    lines: Receiver<String>,
    screens: Rect,
    fill: Fill,
    radius: f32,
    /// What is lit now, and the scale it was made for.
    panel: Cell<Option<(Panel, f32)>>,
}

impl Landing {
    fn follow(&self) {
        let mut last = None;
        loop {
            match self.lines.try_recv() {
                Ok(line) => last = Some(line),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return window::quit(),
            }
        }
        if let Some(line) = last
            && let Err(error) = self.light(place_of(&line))
        {
            eprintln!("mochi-tiles: showing where a tile lands: {error}");
        }
    }

    fn light(&self, place: Option<(Rect, f32)>) -> mochi_windows::Result<()> {
        let old = self.panel.take();
        let Some((place, scale)) = place else { return self.layer.clear_panels() };
        let (x, y) = ((place.x - self.screens.x) as f32, (place.y - self.screens.y) as f32);
        let (w, h) = (place.width as f32, place.height as f32);
        let panel = match old.filter(|(_, of)| *of == scale) {
            Some((panel, _)) => {
                panel.set_rect(x, y, w, h)?;
                panel
            }
            None => {
                self.layer.clear_panels()?;
                self.layer.add_panel(x, y, w, h, self.radius * scale, self.fill)?
            }
        };
        self.panel.set(Some((panel, scale)));
        Ok(())
    }
}

fn bar_json(Bar { place, scale, shown, tabs }: &Bar) -> Json {
    fn number(value: impl ToString) -> Json {
        Json::Number(value.to_string())
    }
    let tab = |(id, (title, asks)): &(Id, view::Tab)| {
        poke::object([("id", number(id)), ("title", poke::text(title)), ("asks", Json::Bool(*asks))])
    };
    poke::object([
        ("place", Json::Array([place.x, place.y, place.width, place.height].map(number).into())),
        ("scale", number(scale)),
        ("shown", number(shown)),
        ("tabs", Json::Array(tabs.iter().map(tab).collect())),
    ])
}

fn bars_of(line: &str) -> Vec<Bar> {
    fn number<T: std::str::FromStr>(json: &Json) -> Option<T> {
        if let Json::Number(text) = json { text.parse().ok() } else { None }
    }
    let tab = |json: &Json| {
        let title = json.get("title")?.as_str()?.to_string();
        Some((number(json.get("id")?)?, (title, json.get("asks") == Some(&Json::Bool(true)))))
    };
    let bar = |json: &Json| {
        let place: Vec<i32> = json.get("place")?.items().iter().filter_map(number).collect();
        let [x, y, width, height] = place[..] else { return None };
        Some(Bar {
            place: Rect::new(x, y, width, height),
            scale: number(json.get("scale")?)?,
            shown: number(json.get("shown")?)?,
            tabs: json.get("tabs")?.items().iter().filter_map(tab).collect(),
        })
    };
    json::parse(line).map(|json| json.items().iter().filter_map(bar).collect()).unwrap_or_default()
}

/// A line that says what was pressed.
fn press_line(press: Press) -> String {
    match press {
        Press::Tab(id) => format!("tab {id}"),
        Press::Turn(id, forward) => format!("{} {id}", if forward { "next" } else { "previous" }),
    }
}

fn press_of(line: &str) -> Option<Press> {
    let (what, id) = line.split_once(' ')?;
    let id = id.parse().ok()?;
    match what {
        "tab" => Some(Press::Tab(id)),
        "next" | "previous" => Some(Press::Turn(id, what == "next")),
        _ => None,
    }
}

/// A window for each group's tabs. A window that is never shown hears the lines.
fn show_tabs(theme: Theme) -> mochi_windows::Result<()> {
    let compositor = Compositor::for_current_thread()?;
    let painter = Rc::new(Painter::new(&compositor)?);
    let theme = Rc::new(theme);
    let spec = WindowSpec { title: "Mochi Tiles tabs", kind: WindowKind::Hidden, rect: Rect::default() };
    let work: Rc<OnceCell<Receiver<String>>> = Rc::default();
    let (lines, shown) = (work.clone(), RefCell::new(Vec::<Rc<TabBar>>::new()));
    let hears = Window::create(&spec, move |_, event| {
        let (WindowEvent::Wake, Some(lines)) = (event, lines.get()) else { return };
        let mut last = None;
        loop {
            match lines.try_recv() {
                Ok(line) => last = Some(line),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return window::quit(),
            }
        }
        let Some(bars) = last.map(|line| bars_of(&line)) else { return };
        let Ok(mut shown) = shown.try_borrow_mut() else { return };
        while shown.len() > bars.len() {
            shown.pop().into_iter().for_each(|bar| bar.window.destroy());
        }
        for (at, bar) in bars.into_iter().enumerate() {
            let done = match shown.get(at) {
                Some(there) => there.set(bar),
                None => TabBar::new(&compositor, &painter, &theme, bar).map(|new| shown.push(new)),
            };
            if let Err(error) = done {
                eprintln!("mochi-tiles: showing the tabs of a group: {error}");
            }
        }
    })?;
    if let Some(lines) = listen(&hears) {
        let _ = work.set(lines);
        // What came before is waiting in the lines.
        hears.waker().wake();
        window::run_message_loop();
    }
    hears.destroy();
    Ok(())
}

struct TabBar {
    window: Window,
    panel: Panel,
    surface: Surface,
    painter: Rc<Painter>,
    theme: Rc<Theme>,
    bar: RefCell<Bar>,
    /// The tab under the pointer.
    under: Cell<Option<usize>>,
    /// How far the wheel went since the last tab.
    turned: Cell<i32>,
    _layer: Layer,
}

impl TabBar {
    fn new(
        compositor: &Compositor,
        painter: &Rc<Painter>,
        theme: &Rc<Theme>,
        bar: Bar,
    ) -> mochi_windows::Result<Rc<Self>> {
        let own: Rc<OnceCell<Rc<Self>>> = Rc::default();
        let this = own.clone();
        let spec = WindowSpec { title: "Mochi Tiles tabs", kind: WindowKind::Overlay, rect: bar.place };
        let window = Window::create(&spec, move |_, event| {
            if let Some(this) = this.get() {
                this.event(event);
            }
        })?;
        let make = || {
            let layer = Layer::attach(compositor, &window)?;
            let (w, h) = (bar.place.width.max(1), bar.place.height.max(1));
            let radius = view::tab_radius(theme, h as f32 / bar.scale) * bar.scale;
            let panel = layer.add_panel(0.0, 0.0, w as f32, h as f32, radius, Fill::panel(theme, bar.scale))?;
            let surface = painter.surface(w as u32, h as u32)?;
            layer.add_surface(&surface, 0.0, 0.0)?;
            Ok((layer, panel, surface))
        };
        let (layer, panel, surface) = make().inspect_err(|_: &mochi_windows::Error| window.destroy())?;
        let new = Rc::new(Self {
            window,
            panel,
            surface,
            painter: painter.clone(),
            theme: theme.clone(),
            bar: RefCell::new(bar.clone()),
            under: Cell::default(),
            turned: Cell::default(),
            _layer: layer,
        });
        let _ = own.set(new.clone());
        new.draw()?;
        state::put_behind(window.id(), WindowId::from_raw(bar.shown));
        window.show();
        Ok(new)
    }

    fn set(&self, bar: Bar) -> mochi_windows::Result<()> {
        let old = self.bar.replace(bar.clone());
        if old.place != bar.place {
            let (w, h) = (bar.place.width.max(1), bar.place.height.max(1));
            self.window.set_rect(bar.place)?;
            self.surface.resize(w as u32, h as u32)?;
            self.panel.set_rect(0.0, 0.0, w as f32, h as f32)?;
        }
        if old != bar {
            self.draw()?;
        }
        state::put_behind(self.window.id(), WindowId::from_raw(bar.shown));
        Ok(())
    }

    fn draw(&self) -> mochi_windows::Result<()> {
        let bar = self.bar.borrow();
        let tabs: Vec<view::Tab> = bar.tabs.iter().map(|(_, tab)| tab.clone()).collect();
        let shown = bar.tabs.iter().position(|(id, _)| *id == bar.shown).unwrap_or(0);
        let size = (bar.place.width as f32 / bar.scale, bar.place.height as f32 / bar.scale);
        self.painter.draw(&self.surface, &view::tabs(&tabs, shown, self.under.get(), size, &self.theme), bar.scale)
    }

    fn at(&self, x: i32) -> Option<usize> {
        let bar = self.bar.borrow();
        let at = usize::try_from(x).ok()? * bar.tabs.len() / bar.place.width.max(1) as usize;
        (at < bar.tabs.len()).then_some(at)
    }

    fn event(&self, event: WindowEvent) {
        let under = match event {
            WindowEvent::MouseMove { x, .. } => self.at(x),
            WindowEvent::MouseLeave => None,
            WindowEvent::Click { button: MouseButton::Left, x, .. } => {
                let id = self.at(x).map(|at| self.bar.borrow().tabs[at].0);
                return id.map(Press::Tab).into_iter().for_each(say);
            }
            WindowEvent::Wheel { delta, .. } => {
                const NOTCH: i32 = 120;
                let turned = self.turned.get() + delta;
                self.turned.set(turned % NOTCH);
                // Towards the user goes on, as it does in a page.
                return (0..turned.abs() / NOTCH).for_each(|_| say(Press::Turn(self.bar.borrow().shown, turned < 0)));
            }
            _ => return,
        };
        if self.under.replace(under) != under {
            let _ = self.draw();
        }
    }
}

fn say(press: Press) {
    let mut out = std::io::stdout();
    let _ = writeln!(out, "{}", press_line(press)).and_then(|()| out.flush());
}

#[cfg(test)]
mod tests {
    use mochi_glaze::Scheme;

    use super::*;

    #[test]
    fn the_other_process_hears_what_it_is_told() {
        let words = ["Resize", "\u{2190}  \"", "Esc ends"].map(str::to_string);
        let work = Rect::new(-1440, -634, 1440, 2560);
        let words = Shows::Words { words, work, scale: 1.5 };
        for (shows, wash) in [(words, true), (Shows::Landing { screens: work }, false), (Shows::Tabs, true)] {
            let mut theme = mochi_look::sample(Scheme::Light);
            theme.wash = theme.wash.filter(|_| wash);
            theme.radius = 7.5;
            let (heard_shows, heard) = heard(&told(&shows, &theme).to_string()).unwrap();
            assert_eq!(heard_shows, shows);
            assert_eq!((heard.palette.accent, heard.palette.text), (theme.palette.accent, theme.palette.text));
            assert_eq!((heard.wash, heard.radius, heard.motion), (theme.wash, 7.5, theme.motion));
        }
        assert_eq!(place_of("-1432 -626 1424 2544 1.25"), Some((Rect::new(-1432, -626, 1424, 2544), 1.25)));
        assert_eq!(place_of(""), None);
        let tabs = vec![(66190, ("a \"b\"\n\u{105}".to_string(), true)), (7, (String::new(), false))];
        let bars = vec![Bar { place: work, scale: 1.25, shown: 7, tabs }; 2];
        assert_eq!(bars_of(&Json::Array(bars.iter().map(bar_json).collect()).to_string()), bars);
        assert!(bars_of("[]").is_empty() && bars_of("").is_empty());
        for press in [Press::Tab(66190), Press::Turn(7, true), Press::Turn(7, false)] {
            assert_eq!(press_of(&press_line(press)), Some(press));
        }
        assert_eq!(press_of("tab me"), None);
        assert!(heard("").is_none() && heard("{}").is_none());
    }
}
