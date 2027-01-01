//! Order of the pieces of the toolbar, which the user drags while holding Control, kept in the
//! layout file.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use serde::{Deserialize, Serialize};
use slint::winit_030::winit::event::WindowEvent;
use slint::winit_030::{EventResult, WinitWindowAccessor};
use slint::{ComponentHandle, Model, ModelRc, VecModel, Weak};

use crate::AppWindow;

/// A piece of the toolbar. The interface knows each one by its place in `ITEMS`.
#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Item {
    Tabs,
    NewTab,
    Shells,
    Settings,
}

/// Every piece, in the order of a new installation.
const ITEMS: [Item; 4] = [Item::Tabs, Item::NewTab, Item::Shells, Item::Settings];

/// The pieces on each side of the toolbar, from left to right.
#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Sides {
    left: Vec<Item>,
    right: Vec<Item>,
}

/// The content of the layout file.
#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Layout {
    toolbar: Sides,
}

impl Layout {
    /// Reads the saved layout, completed so that each piece is there exactly once.
    fn load() -> Self {
        let mut layout: Self = layout_file()
            .and_then(|path: PathBuf| std::fs::read(path).ok())
            .and_then(|content: Vec<u8>| serde_json::from_slice(&content).ok())
            .unwrap_or_default();
        let mut seen: Vec<Item> = Vec::new();
        let mut is_new = |item: &Item| {
            let new: bool = !seen.contains(item);
            seen.push(*item);
            new
        };
        layout.toolbar.left.retain(&mut is_new);
        layout.toolbar.right.retain(&mut is_new);
        let missing: Vec<Item> = ITEMS
            .into_iter()
            .filter(|item: &Item| is_new(item))
            .collect();
        layout.toolbar.left.extend(missing);
        layout
    }

    /// Writes the layout file.
    fn save(&self) -> std::io::Result<()> {
        let Some(path) = layout_file() else {
            return Ok(());
        };
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder)?;
        }
        std::fs::write(path, serde_json::to_vec_pretty(self)?)
    }

    /// Puts a piece where its center is being dragged, given the widths of all of them.
    ///
    /// It goes to the side of the middle of the free room where its center is, before the
    /// pieces of that side whose center is further right.
    fn drag(&mut self, item: Item, center: f32, bar_width: f32, widths: &[f32]) {
        let sides: &mut Sides = &mut self.toolbar;
        sides.left.retain(|other: &Item| *other != item);
        sides.right.retain(|other: &Item| *other != item);
        let width_of = |piece: &Item| widths.get(*piece as usize).copied().unwrap_or(0.0);
        let left_end: f32 = sides.left.iter().map(width_of).sum();
        let right_start: f32 = bar_width - sides.right.iter().map(width_of).sum::<f32>();
        let to_right: bool = center > (left_end + right_start) / 2.0;
        let (side, mut start): (&mut Vec<Item>, f32) = if to_right {
            (&mut sides.right, right_start)
        } else {
            (&mut sides.left, 0.0)
        };
        let mut index: usize = 0;
        for piece in side.iter() {
            let width: f32 = width_of(piece);
            if center < start + width / 2.0 {
                break;
            }
            start += width;
            index += 1;
        }
        side.insert(index, item);
    }

    /// Gives the interface the slot of each piece and how many are on the left.
    fn show(&self, window: &AppWindow) {
        let order: Vec<Item> = [&self.toolbar.left[..], &self.toolbar.right[..]].concat();
        let slots: Vec<i32> = ITEMS
            .iter()
            .map(|item: &Item| {
                let slot: Option<usize> = order.iter().position(|other: &Item| other == item);
                slot.unwrap_or_default() as i32
            })
            .collect();
        let shown: ModelRc<i32> = window.get_toolbar_slots();
        if shown.iter().ne(slots.iter().copied()) {
            window.set_toolbar_slots(ModelRc::new(VecModel::from(slots)));
        }
        window.set_toolbar_left(self.toolbar.left.len() as i32);
    }
}

/// Shows the saved toolbar, moves its pieces as they are dragged, saves it when the
/// arranging ends and ends it when the window loses the keyboard.
pub fn connect(window: &AppWindow) {
    let layout: Rc<RefCell<Layout>> = Rc::new(RefCell::new(Layout::load()));
    layout.borrow().show(window);

    let weak: Weak<AppWindow> = window.as_weak();
    let dragged: Rc<RefCell<Layout>> = Rc::clone(&layout);
    window.on_toolbar_dragged(
        move |item: i32, center: f32, bar_width: f32, widths: ModelRc<f32>| {
            let item: Option<&Item> = usize::try_from(item).ok().and_then(|i: usize| ITEMS.get(i));
            if let (Some(window), Some(item)) = (weak.upgrade(), item) {
                let widths: Vec<f32> = widths.iter().collect();
                let mut layout: std::cell::RefMut<'_, Layout> = dragged.borrow_mut();
                layout.drag(*item, center, bar_width, &widths);
                layout.show(&window);
            }
        },
    );
    window.on_arranged(move || {
        if let Err(error) = layout.borrow().save() {
            eprintln!("Otter could not save the layout: {error}");
        }
    });

    let weak: Weak<AppWindow> = window.as_weak();
    window
        .window()
        .on_winit_window_event(move |_: &slint::Window, event: &WindowEvent| {
            if matches!(event, WindowEvent::Focused(false))
                && let Some(window) = weak.upgrade()
            {
                window.invoke_stop_arranging();
            }
            EventResult::Propagate
        });
}

/// Where the layout is kept.
fn layout_file() -> Option<PathBuf> {
    dirs::home_dir().map(|home: PathBuf| home.join(".otter").join("layout.json"))
}
