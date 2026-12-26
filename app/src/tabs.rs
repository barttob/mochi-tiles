//! The tabs of groups: a window for each group, right behind the one it shows, so that whatever covers that covers its tabs.

use std::cell::{Cell, OnceCell, RefCell};
use std::rc::{Rc, Weak};
use std::sync::mpsc::Sender;

use mochi_core::geometry::Rect;
use mochi_glaze::Theme;
use mochi_ui::{DrawOp, RectF};
use mochi_windows::toplevel::WindowId;
use mochi_windows::window::{MouseButton, Waker, Window, WindowEvent, WindowKind, WindowSpec};
use tiles_core::Id;
use tiles_windows::paint::{self, Painter};
use tiles_windows::state;

use crate::view::{self, Tab};

/// The tabs of one group.
#[derive(Clone, Debug, PartialEq)]
pub struct Bar {
    pub place: Rect,
    pub scale: f32,
    /// The window whose tab is shown.
    pub shown: Id,
    pub tabs: Vec<(Id, Tab)>,
}

/// What the user does with the tabs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    /// Goes to that window.
    Tab(Id),
    /// Turned the wheel over the group of that window: on to the next tab, or to the one before.
    Turn(Id, bool),
}

/// What all bars need.
struct Tools {
    painter: Painter,
    theme: Theme,
    pressed: Sender<Press>,
    waker: Waker,
}

/// On show until it is dropped.
pub struct Tabs {
    tools: Rc<Tools>,
    shown: Vec<Rc<TabBar>>,
    /// The window in front when they were put behind theirs.
    front: Option<Id>,
}

impl Tabs {
    pub fn new(theme: Theme, pressed: Sender<Press>, waker: Waker) -> mochi_windows::Result<Self> {
        let tools = Tools { painter: Painter::new()?, theme, pressed, waker };
        Ok(Self { tools: Rc::new(tools), shown: Vec::new(), front: None })
    }

    pub fn theme(&self) -> &Theme {
        &self.tools.theme
    }

    /// Shows these, and no others any more. A window that comes to the front leaves its tabs where they were, so `front` counts too.
    pub fn show(&mut self, bars: Vec<Bar>, front: Option<Id>) -> mochi_windows::Result<()> {
        let is_new = self.front != front;
        self.front = front;
        self.shown.truncate(bars.len());
        for (at, bar) in bars.into_iter().enumerate() {
            match self.shown.get(at) {
                Some(there) => there.set(bar, is_new)?,
                None => self.shown.push(TabBar::new(&self.tools, bar)?),
            }
        }
        Ok(())
    }
}

struct TabBar {
    window: Window,
    tools: Rc<Tools>,
    bar: RefCell<Bar>,
    /// The tab under the pointer.
    under: Cell<Option<usize>>,
    /// How far the wheel went since the last tab.
    turned: Cell<i32>,
}

impl TabBar {
    fn new(tools: &Rc<Tools>, bar: Bar) -> mochi_windows::Result<Rc<Self>> {
        let own: Rc<OnceCell<Weak<Self>>> = Rc::default();
        let this = own.clone();
        let spec = WindowSpec { title: "Mochi Tiles tabs", kind: WindowKind::Hidden, rect: bar.place };
        let window = Window::create(&spec, move |_, event| {
            if let Some(this) = this.get().and_then(Weak::upgrade) {
                this.event(event);
            }
        })?;
        paint::prepare(window.id());
        let (under, turned) = (Cell::default(), Cell::default());
        let new = Rc::new(Self { window, tools: tools.clone(), bar: RefCell::new(bar), under, turned });
        let _ = own.set(Rc::downgrade(&new));
        new.draw()?;
        new.put_behind();
        window.show();
        Ok(new)
    }

    fn set(&self, bar: Bar, is_new_front: bool) -> mochi_windows::Result<()> {
        let has_changed = *self.bar.borrow() != bar;
        if has_changed {
            *self.bar.borrow_mut() = bar;
            self.draw()?;
        }
        if has_changed || is_new_front {
            self.put_behind();
        }
        Ok(())
    }

    fn put_behind(&self) {
        state::put_behind(self.window.id(), WindowId::from_raw(self.bar.borrow().shown));
    }

    fn draw(&self) -> mochi_windows::Result<()> {
        let Tools { painter, theme, .. } = &*self.tools;
        let bar = self.bar.borrow();
        let tabs: Vec<Tab> = bar.tabs.iter().map(|(_, tab)| tab.clone()).collect();
        let shown = bar.tabs.iter().position(|(id, _)| *id == bar.shown).unwrap_or(0);
        let size = (bar.place.width as f32 / bar.scale, bar.place.height as f32 / bar.scale);
        // Glass would need the graphics device.
        let mut ops = vec![DrawOp::Fill {
            rect: RectF::new(0.0, 0.0, size.0, size.1),
            radius: view::tab_radius(theme, size.1),
            colour: theme.palette.surface.with_alpha(255),
        }];
        ops.extend(view::tabs(&tabs, shown, self.under.get(), size, theme));
        painter.show(self.window.id(), bar.place, &ops, bar.scale)
    }

    fn event(&self, event: WindowEvent) {
        let at = |x: i32| tab_at(x, self.bar.borrow().place.width, self.bar.borrow().tabs.len());
        let say = |press| {
            let _ = self.tools.pressed.send(press);
            self.tools.waker.wake();
        };
        let under = match event {
            WindowEvent::MouseMove { x, .. } => at(x),
            WindowEvent::MouseLeave => None,
            WindowEvent::Click { button: MouseButton::Left, x, .. } => {
                return at(x).map(|at| Press::Tab(self.bar.borrow().tabs[at].0)).into_iter().for_each(say);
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

impl Drop for TabBar {
    fn drop(&mut self) {
        self.window.destroy();
    }
}

/// The tab at `x` of `width` pixels, when there are `count`.
fn tab_at(x: i32, width: i32, count: usize) -> Option<usize> {
    let at = usize::try_from(x).ok()? * count / usize::try_from(width.max(1)).ok()?;
    (at < count).then_some(at)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_pixel_belongs_to_the_tab_it_is_on() {
        let tabs: Vec<_> = [-1, 0, 332, 334, 999, 1000].map(|x| tab_at(x, 1000, 3)).into();
        assert_eq!(tabs, [None, Some(0), Some(0), Some(1), Some(2), None]);
        assert_eq!(tab_at(0, 0, 0), None);
    }
}
