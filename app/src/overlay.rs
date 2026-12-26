//! Says at the bottom of a screen that a mode is on, while it is. Drawing takes a graphics device: 20 MB that Windows does not give back,
//! and longer to make than a shortcut may take. So a process of its own draws, and is gone with the mode.

use std::cell::OnceCell;
use std::io::{BufRead as _, Read as _, Write as _};
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::sync::mpsc::{self, Sender};
use std::thread;

use mochi_core::geometry::Rect;
use mochi_core::json::{self, Json};
use mochi_core::poke;
use mochi_glaze::{Rgba, Theme};
use mochi_windows::composition::{Compositor, Fill, Layer};
use mochi_windows::paint::Painter;
use mochi_windows::window::{self, Window, WindowEvent, WindowKind, WindowSpec};
use tiles_core::world::Screen;

use crate::view;

/// From the bottom of the screen, and how far it slides, DIPs.
const ABOVE: f32 = 40.0;
const SLIDE: f32 = 8.0;
const FADE_MS: u32 = 120;
const FADED: usize = 1;

/// On show until it is dropped.
pub struct Overlay {
    _until: Sender<()>,
}

impl Overlay {
    /// Never waits. What fails is said in the terminal: the mode works without being shown.
    pub fn show(words: &[String; 3], screen: &Screen, theme: &Theme) -> Self {
        let line = told(words, screen, theme).to_string();
        let (until, dropped) = mpsc::channel::<()>();
        let run = move || {
            let started = std::env::current_exe().and_then(|exe| {
                let mut child = Command::new(exe).arg("overlay").stdin(Stdio::piped()).spawn()?;
                child.stdin.as_mut().map_or(Ok(()), |to| writeln!(to, "{line}"))?;
                Ok(child)
            });
            match started {
                // It ends when this end of the pipe closes, also when this process is ended by force.
                Ok(_child) => drop(dropped.recv()),
                Err(error) => eprintln!("mochi-tiles: showing the mode: {error}"),
            }
        };
        let _ = thread::Builder::new().name("tiles-mode".into()).spawn(run);
        Self { _until: until }
    }
}

/// What the other process is told: also the colours, since those of the wallpaper take a while to find out.
fn told(words: &[String; 3], screen: &Screen, theme: &Theme) -> Json {
    fn number(value: impl ToString) -> Json {
        Json::Number(value.to_string())
    }
    let Rect { x, y, width, height } = screen.work;
    let mut theme = theme.clone();
    let wash = theme.wash.is_some();
    let bits = |colour: &mut Rgba| number(u32::from_be_bytes([colour.r, colour.g, colour.b, colour.a]));
    let colours = colours(&mut theme).into_iter().map(bits).collect();
    poke::object([
        ("words", Json::Array(words.iter().map(|word| poke::text(word)).collect())),
        ("work", Json::Array([x, y, width, height].map(number).into())),
        ("scale", number(screen.scale)),
        ("radius", number(theme.radius)),
        ("motion", Json::Bool(theme.motion)),
        ("wash", Json::Bool(wash)),
        ("colours", Json::Array(colours)),
    ])
}

/// The other way round. Fonts and sizes come from the settings.
fn heard(line: &str) -> Option<([String; 3], Rect, f32, Theme)> {
    let told = json::parse(line)?;
    let items = |key: &str| told.get(key).map(Json::items).unwrap_or_default();
    let number = |json: &Json| match json {
        Json::Number(text) => text.parse::<f64>().ok(),
        _ => None,
    };
    let words: Vec<String> = items("words").iter().filter_map(|word| word.as_str().map(str::to_string)).collect();
    let work: Vec<i32> = items("work").iter().filter_map(|side| Some(number(side)? as i32)).collect();
    let [x, y, width, height] = work[..] else { return None };
    let is = |key: &str| told.get(key) == Some(&Json::Bool(true));
    let mut theme = mochi_look::quick();
    theme.radius = number(told.get("radius")?)? as f32;
    theme.motion = is("motion");
    theme.wash = is("wash").then_some([Rgba::rgb(0, 0, 0); 2]);
    for (colour, bits) in colours(&mut theme).into_iter().zip(items("colours")) {
        let [r, g, b, a] = (number(bits)? as u32).to_be_bytes();
        *colour = Rgba { r, g, b, a };
    }
    Some((words.try_into().ok()?, Rect::new(x, y, width, height), number(told.get("scale")?)? as f32, theme))
}

/// Those that the overlay is drawn with.
fn colours(theme: &mut Theme) -> Vec<&mut Rgba> {
    let p = &mut theme.palette;
    let own = [&mut p.surface, &mut p.text, &mut p.text_muted, &mut p.accent, &mut p.border];
    own.into_iter().chain(theme.wash.iter_mut().flatten()).collect()
}

/// The overlay role: shows what `Overlay::show` writes to its input, until that is closed.
pub fn role() -> Result<(), String> {
    let mut line = String::new();
    std::io::stdin().lock().read_line(&mut line).map_err(|error| error.to_string())?;
    let (words, work, scale, theme) = heard(&line).ok_or("overlay is for Mochi Tiles itself to start")?;
    run(&words, work, scale, &theme).map_err(|error| error.to_string())
}

fn run(words: &[String; 3], work: Rect, s: f32, theme: &Theme) -> mochi_windows::Result<()> {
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
        let waker = window.waker();
        let wait = move || {
            // Nothing more comes; it ends when the mode does.
            let _ = std::io::stdin().lock().read_to_end(&mut Vec::new());
            waker.wake();
        };
        if thread::Builder::new().name("tiles-mode".into()).spawn(wait).is_ok() {
            window.show();
            window::run_message_loop();
        }
    });
    window.destroy();
    done
}

#[cfg(test)]
mod tests {
    use mochi_glaze::Scheme;

    use super::*;

    #[test]
    fn the_other_process_hears_what_it_is_told() {
        let words = ["Resize", "\u{2190}  \"", "Esc ends"].map(str::to_string);
        let work = Rect::new(-1440, -634, 1440, 2560);
        let screen = Screen { name: "A".into(), key: "A".into(), work, scale: 1.5 };
        for wash in [true, false] {
            let mut theme = mochi_look::sample(Scheme::Light);
            theme.wash = theme.wash.filter(|_| wash);
            theme.radius = 7.5;
            let (heard_words, at, scale, heard) = heard(&told(&words, &screen, &theme).to_string()).unwrap();
            assert_eq!((heard_words, at, scale), (words.clone(), work, 1.5));
            assert_eq!((heard.palette.accent, heard.palette.text), (theme.palette.accent, theme.palette.text));
            assert_eq!((heard.wash, heard.radius, heard.motion), (theme.wash, 7.5, theme.motion));
        }
        assert!(heard("").is_none() && heard("{}").is_none());
    }
}
