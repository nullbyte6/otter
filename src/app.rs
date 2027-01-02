//! What Otter does with the keys, the mouse, the tabs and the screens of their shells.

use std::error::Error;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use arboard::Clipboard;
use otter_core::{CursorShape, Handoff, Launch, Position, Session, Snapshot};
use slint::{ComponentHandle, ModelRc, PhysicalSize, VecModel, Weak};

use crate::appearance;
use crate::arguments::Options;
use crate::colors::{Rgb, Scheme};
use crate::fade::{Colors, Fade};
use crate::history::{self, History};
use crate::hotkey::{self, Shortcut};
use crate::keyboard::{self, BlockAction, Command, Modifiers};
use crate::layout::CellSize;
use crate::links::{self, Link};
use crate::palette::{self, Palette, Values};
use crate::profiles::{self, Profile};
use crate::renderer::{Highlight, Renderer};
use crate::search::Search;
use crate::selection::Selection;
use crate::settings::{ACCENTS, Fonts, Settings};
use crate::tabs::{self, Tab};
use crate::themes::{self, AUTOMATIC, Theme};
use crate::{AppWindow, DurationLabel, Integration, LinkLabel, Setting, TabInfo};

/// Lines that one step of the mouse wheel moves.
const WHEEL_LINES: isize = 3;

/// Lines of a pasted text that the warning shows.
const PREVIEW_LINES: usize = 8;

/// Size of the code until the user changes it, in logical pixels.
const DEFAULT_TERMINAL_SIZE: i32 = 15;

/// Shortest time between two redraws that the output of a shell asks for.
const FRAME: Duration = Duration::from_millis(16);

/// Columns and rows of the grid until the window is measured.
const INITIAL_SIZE: (usize, usize) = (80, 24);

/// What the first tab of the window shows.
pub enum FirstTab {
    /// A shell, as the arguments asked for it.
    Shell(Options),
    /// A console that Windows handed over.
    Console(Handoff),
}

/// The folder of the running executable, which the shells can then call Otter from.
fn own_folder() -> Option<PathBuf> {
    let executable: PathBuf = std::env::current_exe().ok()?;
    executable.parent().map(Path::to_path_buf)
}

/// What exists once the graphics device is ready.
///
/// There is always at least one tab until the window closes.
pub struct Terminal {
    renderer: Renderer,
    window: Weak<AppWindow>,
    pending: Arc<AtomicBool>,
    tabs: Vec<Tab>,
    active: usize,
    next_id: i32,
    bar: Rc<VecModel<TabInfo>>,
    settings: Settings,
    fonts: Fonts,
    profiles: Vec<Profile>,
    pending_scroll: isize,
    search: Search,
    history: History,
    links: Vec<Link>,
    palette: Palette,
    themes: Vec<Theme>,
    fade: Fade,
    held_paste: Option<(i32, String)>,
    selecting: bool,
    size: (usize, usize),
    line_numbers: Vec<usize>,
}

impl Terminal {
    /// A terminal with one tab.
    ///
    /// `pending` is set while a redraw that a shell asked for has not run yet.
    pub fn new(
        mut renderer: Renderer,
        window: Weak<AppWindow>,
        pending: Arc<AtomicBool>,
        first: FirstTab,
    ) -> Result<Self, Box<dyn Error>> {
        let mut fonts: Fonts = renderer.load_fonts();
        let themes: Vec<Theme> = themes::load();
        fonts.themes = std::iter::once(AUTOMATIC.to_string())
            .chain(themes.iter().map(|theme: &Theme| theme.name.clone()))
            .collect();
        let profiles: Vec<Profile> = profiles::detect();
        let settings: Settings = Settings::load(&fonts, &profiles);
        let bar: Rc<VecModel<TabInfo>> = Rc::new(VecModel::default());
        if let Some(opened) = window.upgrade() {
            opened.set_tabs(ModelRc::from(Rc::clone(&bar)));
            appearance::show(&opened, &settings, &fonts, &profiles);
        }
        let mut terminal: Self = Self {
            renderer,
            window,
            pending,
            tabs: Vec::new(),
            active: 0,
            next_id: 0,
            bar,
            settings,
            fonts,
            profiles,
            pending_scroll: 0,
            search: Search::default(),
            history: History::default(),
            links: Vec::new(),
            palette: Palette::default(),
            themes,
            fade: Fade::default(),
            held_paste: None,
            selecting: false,
            size: INITIAL_SIZE,
            line_numbers: Vec::new(),
        };
        terminal.apply_font();
        match first {
            FirstTab::Shell(options) => terminal.open_first(options)?,
            FirstTab::Console(handoff) => terminal.adopt(handoff)?,
        }
        Ok(terminal)
    }

    /// Opens the first tab with the shell and folder asked for, or else the default ones,
    /// and types there the asked command.
    fn open_first(&mut self, options: Options) -> Result<(), Box<dyn Error>> {
        let index: usize = options
            .profile
            .and_then(|name: String| profiles::position(&self.profiles, &name))
            .unwrap_or_else(|| self.default_index());
        self.open_shell(index, options.folder)?;
        if let Some(command) = options.command
            && let Some(tab) = self.tabs.last()
        {
            tab.session.send(format!("{command}\r").as_bytes());
        }
        Ok(())
    }

    /// Starts the default shell in a new tab and shows it.
    pub fn open_tab(&mut self) -> Result<(), Box<dyn Error>> {
        self.open_profile(self.default_index())
    }

    /// Place of the default shell among the found ones.
    fn default_index(&self) -> usize {
        self.settings.profile(&self.profiles).unwrap_or(0)
    }

    /// Starts one of the found shells in a new tab and shows it.
    pub fn open_profile(&mut self, index: usize) -> Result<(), Box<dyn Error>> {
        self.open_shell(index, None)
    }

    /// Starts a shell in a folder or, without one, in the folder of the settings.
    fn open_shell(&mut self, index: usize, folder: Option<PathBuf>) -> Result<(), Box<dyn Error>> {
        let profile: &Profile = self.profiles.get(index).ok_or("there is no such shell")?;
        let launch: Launch = Launch {
            program: profile.program.clone(),
            arguments: profile.arguments.clone(),
            folder: folder.or_else(|| self.settings.start_folders.get(&profile.name).cloned()),
            added_path: own_folder(),
        };
        let name: String = profile.name.clone();
        let id: i32 = self.next_id;
        let session: Session = start_session(&launch, id, self.size, &self.window, &self.pending)?;
        self.add_tab(name, session);
        Ok(())
    }

    /// Shows in a new tab a console that Windows handed over.
    fn adopt(&mut self, handoff: Handoff) -> Result<(), Box<dyn Error>> {
        let session: Session = adopt_session(
            handoff,
            self.next_id,
            self.size,
            &self.window,
            &self.pending,
        )?;
        self.add_tab("Console".to_string(), session);
        Ok(())
    }

    /// Puts a session in a new tab and shows it.
    fn add_tab(&mut self, profile: String, session: Session) {
        self.tabs.push(Tab {
            id: self.next_id,
            profile,
            session,
            selection: None,
        });
        self.next_id += 1;
        self.active = self.tabs.len() - 1;
    }

    /// Closes a tab, ending its shell. The window closes with the last one.
    pub fn close_tab(&mut self, id: i32) {
        let Some(index) = self.index_of(id) else {
            return;
        };
        self.tabs.remove(index);
        if self.active > index || self.active >= self.tabs.len() {
            self.active = self.active.saturating_sub(1);
        }
        if self.tabs.is_empty() {
            let _ = slint::quit_event_loop();
        }
    }

    /// Takes out of the bar a tab that has finished closing.
    pub fn forget_tab(&mut self, id: i32) {
        tabs::remove_row(&self.bar, id);
    }

    /// Shows a tab.
    pub fn select_tab(&mut self, id: i32) {
        if let Some(index) = self.index_of(id) {
            self.active = index;
            self.selecting = false;
            self.links.clear();
        }
    }

    /// Runs the command of a key press, or sends the key to the shell.
    pub fn press(&mut self, text: &str, modifiers: Modifiers) {
        if !self.links.is_empty() {
            self.choose_link(text);
            return;
        }
        if self.press_on_block(text, modifiers) {
            return;
        }
        let full_screen: bool = self
            .tabs
            .get(self.active)
            .is_some_and(|tab: &Tab| tab.session.is_full_screen());
        match keyboard::command(text, modifiers, self.marked().is_some(), full_screen) {
            Some(command) => self.run(command),
            None => self.type_key(text, modifiers),
        }
    }

    /// Copies the marked text, or pastes when there is none, as the right button does.
    pub fn copy_or_paste(&mut self) {
        if self.marked().is_some() {
            self.copy();
        } else {
            self.paste();
        }
    }

    /// Starts marking at a point of the terminal, in logical pixels.
    pub fn start_selection(&mut self, x: f32, y: f32) {
        let anchor: Position = self.position_at(x, y);
        if let Some(tab) = self.tabs.get_mut(self.active) {
            tab.selection = Some(Selection::new(anchor));
            self.selecting = true;
        }
    }

    /// Marks up to a point, while the button is down.
    pub fn extend_selection(&mut self, x: f32, y: f32) {
        let head: Position = self.position_at(x, y);
        if self.selecting
            && let Some(tab) = self.tabs.get_mut(self.active)
            && let Some(selection) = &mut tab.selection
        {
            selection.extend(head);
        }
    }

    /// Stops marking. A click that marked nothing reveals or hides the secret under it.
    pub fn end_selection(&mut self) {
        if self.selecting
            && self.settings.hide_secrets
            && let Some(tab) = self.tabs.get(self.active)
            && let Some(selection) = tab.selection
            && selection.is_empty()
        {
            tab.session.toggle_secret(selection.range().0);
        }
        self.selecting = false;
    }

    /// Follows the mouse wheel, upwards when `delta` is positive. With animations the
    /// lines move one by one, on the following steps.
    pub fn wheel(&mut self, delta: f32) {
        if delta == 0.0 {
            return;
        }
        self.pending_scroll += WHEEL_LINES * delta.signum() as isize;
        if !self.settings.animations {
            let lines: isize = std::mem::take(&mut self.pending_scroll);
            self.scroll(lines);
        }
    }

    /// Moves part of the lines that the wheel still has to move.
    pub fn scroll_step(&mut self) {
        let lines: isize = self.pending_scroll.signum() * (self.pending_scroll.abs() + 3) / 4;
        self.pending_scroll -= lines;
        self.scroll(lines);
    }

    /// Pastes the text that the warning held, in the tab it was meant for, or drops it.
    pub fn answer_paste(&mut self, accepted: bool) {
        let Some((id, text)) = self.held_paste.take() else {
            return;
        };
        if accepted && let Some(index) = self.index_of(id) {
            self.tabs[index].session.paste(&text);
        }
    }

    /// Lists the commands of the palette that match a query.
    pub fn search_palette(&mut self, window: &AppWindow, query: &str) {
        let values: Values<'_> = Values {
            settings: &self.settings,
            fonts: &self.fonts,
            profiles: &self.profiles,
        };
        self.palette.search(window, query, values);
    }

    /// Runs the command or opens the shell of a row of the palette, which closes it, or
    /// flips the switch of the row.
    pub fn run_palette(&mut self, window: &AppWindow, index: i32) {
        if let Some(command) = self.palette.command(index) {
            window.set_palette_open(false);
            self.run(command);
        } else if let Some(shell) = self.palette.shell(index) {
            window.set_palette_open(false);
            if let Err(error) = self.open_profile(shell) {
                eprintln!("Otter could not open a tab: {error}");
            }
        } else {
            self.adjust_palette(window, index, 0);
        }
    }

    /// Moves the setting of a row of the palette some places.
    pub fn adjust_palette(&mut self, window: &AppWindow, index: i32, places: i32) {
        let Some(setting) = self.palette.setting(index) else {
            return;
        };
        let values: Values<'_> = Values {
            settings: &self.settings,
            fonts: &self.fonts,
            profiles: &self.profiles,
        };
        if let Some(value) = palette::moved(setting, places, values) {
            self.change_from_palette(window, setting, value);
        }
    }

    /// Takes the color typed in the palette as the accent.
    pub fn color_palette(&mut self, window: &AppWindow, index: i32, digits: &str) {
        if let Some(setting) = self.palette.setting(index)
            && let Some(color) = palette::parse_color(digits)
        {
            self.change_from_palette(window, setting, color);
            self.change_from_palette(window, Setting::Accent, ACCENTS.len() as i32);
        }
    }

    /// Changes a setting and lists the palette again with its new value.
    fn change_from_palette(&mut self, window: &AppWindow, setting: Setting, value: i32) {
        self.change_setting(window, setting, value);
        let values: Values<'_> = Values {
            settings: &self.settings,
            fonts: &self.fonts,
            profiles: &self.profiles,
        };
        self.palette.list(window, values);
    }

    /// Lists the saved commands that match a query.
    pub fn filter_history(&mut self, window: &AppWindow, query: &str, failed_only: bool) {
        self.history.filter(window, query, failed_only);
    }

    /// Selects a listed command.
    pub fn select_history(&mut self, window: &AppWindow, index: i32) {
        self.history.select(window, index);
    }

    /// Writes the selected command at the prompt, without running it.
    pub fn insert_history(&mut self, window: &AppWindow) {
        if let Some(command) = self.history.command() {
            window.set_history_open(false);
            self.send_pasted(command);
        }
    }

    /// Puts what the selected command wrote in the clipboard.
    pub fn copy_history(&self) {
        if let Some(output) = self.history.output()
            && let Err(error) = write_clipboard(output)
        {
            eprintln!("Otter could not copy: {error}");
        }
    }

    /// Looks for a text in the history of the active tab.
    pub fn look_for(&mut self, query: &str) {
        self.pending_scroll = 0;
        if let Some(tab) = self.tabs.get(self.active) {
            self.search.look_for(query, &tab.session);
        }
    }

    /// Goes to a newer match of the search, or to an older one when negative.
    pub fn step_search(&mut self, places: isize) {
        self.pending_scroll = 0;
        if let Some(tab) = self.tabs.get(self.active) {
            self.search.step(places, &tab.session);
        }
    }

    /// Applies a change of the settings panel and saves it.
    pub fn change_setting(&mut self, window: &AppWindow, setting: Setting, value: i32) {
        self.settings
            .change(setting, value, &self.fonts, &self.profiles);
        self.keep_settings(window);
        self.apply_font();
    }

    /// Takes another global shortcut, watches for it and saves it.
    pub fn set_global_shortcut(&mut self, window: &AppWindow, shortcut: Shortcut) {
        self.settings.global_shortcut = shortcut;
        hotkey::use_shortcut(shortcut);
        self.keep_settings(window);
    }

    /// Changes the folder where a shell starts, or forgets it when there is none.
    pub fn set_start_folder(&mut self, window: &AppWindow, index: usize, folder: Option<PathBuf>) {
        if let Some(profile) = self.profiles.get(index) {
            let folder: Option<&Path> = folder.as_deref();
            self.settings.set_start_folder(&profile.name, folder);
            self.keep_settings(window);
        }
    }

    /// Fits the grid to the window and shows the tabs and the screen of the active one.
    pub fn draw(&mut self, window: &AppWindow) {
        let scale: f32 = window.window().scale_factor();
        let pixels: PhysicalSize = PhysicalSize::new(
            (window.get_view_width() * scale).round() as u32,
            (window.get_view_height() * scale).round() as u32,
        );
        self.save_finished();
        if pixels.width == 0 || pixels.height == 0 {
            return;
        }
        self.fit_grid(window.get_view_width(), window.get_view_height());
        tabs::update_bar(&self.bar, &self.tabs, self.active);

        let Some(tab) = self.tabs.get(self.active) else {
            return;
        };
        window.set_active_tab(tab.id);
        if window.get_search_open() {
            self.search.refresh(&tab.session);
            window.set_search_count(self.search.count().into());
        }
        let snapshot: Snapshot = tab.session.snapshot(self.settings.hide_secrets);
        let wanted: Colors =
            appearance::colors(&self.settings, &self.themes, appearance::accent(window));
        let scheme: Scheme = self.fade.show(window, wanted, self.settings.animations);
        window.set_scrolling(self.pending_scroll != 0 || self.fade.is_running());
        self.line_numbers.clone_from(&snapshot.numbers);
        if tab.session.has_drawn() {
            window.set_loaded(true);
        }
        window.set_block_selected(tab.session.has_selected_block());
        let highlights: Vec<Highlight> = self.highlights(window.get_search_open(), &scheme);
        match self.renderer.draw(
            &snapshot,
            &highlights,
            &scheme,
            pixels.width,
            pixels.height,
            scale,
        ) {
            Ok(picture) => window.set_picture(picture),
            Err(error) => eprintln!("Otter could not draw: {error}"),
        }
        show_cursor(window, &snapshot, self.renderer.cell());
        show_failures(window, &snapshot, self.renderer.cell());
        show_durations(window, &snapshot, self.renderer.cell());
        show_links(window, &self.links, &snapshot, self.renderer.cell());
        show_blocks(window, &snapshot, self.renderer.cell());
    }

    /// Runs the action of a key on the selected command. Returns whether the key was taken.
    fn press_on_block(&mut self, text: &str, modifiers: Modifiers) -> bool {
        let Some(tab) = self.tabs.get(self.active) else {
            return false;
        };
        if modifiers.control || modifiers.alt || !tab.session.has_selected_block() {
            return false;
        }
        let Some(action) = keyboard::block_action(text) else {
            let modifier_alone: bool = text.chars().next().is_some_and(keyboard::is_modifier);
            if !modifier_alone {
                tab.session.clear_block();
            }
            return modifier_alone;
        };
        match action {
            BlockAction::Previous => tab.session.select_block(false),
            BlockAction::Next => tab.session.select_block(true),
            BlockAction::Fold => tab.session.toggle_fold(),
            BlockAction::Leave => tab.session.leave_block(),
            BlockAction::CopyCommand => copy_text(tab.session.selected_command()),
            BlockAction::CopyOutput => copy_text(tab.session.selected_output()),
            BlockAction::Edit => self.reuse_command(false),
            BlockAction::Run => self.reuse_command(true),
        }
        true
    }

    /// Writes the selected command at the prompt, and runs it when `run`, unless another
    /// one is still running.
    fn reuse_command(&mut self, run: bool) {
        let Some(tab) = self.tabs.get(self.active) else {
            return;
        };
        if tab.session.is_busy() {
            return;
        }
        let Some(command) = tab.session.selected_command() else {
            return;
        };
        if run && !command.contains('\n') {
            tab.session.paste(&command);
            tab.session.send(b"\r");
        } else {
            self.send_pasted(command);
        }
    }

    /// Runs a shortcut of the terminal.
    fn run(&mut self, command: Command) {
        match command {
            Command::Copy => self.copy(),
            Command::Paste => self.paste(),
            Command::PageUp => self.scroll_page(1),
            Command::PageDown => self.scroll_page(-1),
            Command::NewTab => {
                if let Err(error) = self.open_tab() {
                    eprintln!("Otter could not open a tab: {error}");
                }
            }
            Command::CloseTab => {
                if let Some(tab) = self.tabs.get(self.active) {
                    self.close_tab(tab.id);
                }
            }
            Command::NextTab => self.step_tab(1),
            Command::PreviousTab => self.step_tab(-1),
            Command::Search => self.open_search(),
            Command::PreviousPrompt => self.select_block(false),
            Command::NextPrompt => self.select_block(true),
            Command::CopyOutput => self.copy_output(),
            Command::History => self.open_history(),
            Command::Links => self.show_link_letters(),
            Command::Settings => self.toggle_settings(),
            Command::Shells => self.open_shells(),
            Command::Palette => self.open_palette(),
            Command::ZoomIn => self.zoom(self.settings.terminal_size + 1),
            Command::ZoomOut => self.zoom(self.settings.terminal_size - 1),
            Command::ZoomReset => self.zoom(DEFAULT_TERMINAL_SIZE),
            Command::MakeDefaultTerminal => {
                self.change_windows(|windows: Integration<'_>| windows.invoke_make_default())
            }
            Command::RestoreDefaultTerminal => {
                self.change_windows(|windows: Integration<'_>| windows.invoke_restore_default());
            }
            Command::ToggleContextMenu => {
                self.change_windows(|windows: Integration<'_>| {
                    windows.invoke_toggle_context_menu()
                });
            }
        }
    }

    /// Presses a button of the settings about Windows and opens them to show how it went.
    fn change_windows(&self, press: impl FnOnce(Integration<'_>)) {
        if let Some(window) = self.window.upgrade() {
            press(window.global::<Integration>());
            window.set_settings_open(true);
        }
    }

    /// Opens the settings, which take the keyboard, or closes them.
    fn toggle_settings(&self) {
        if let Some(window) = self.window.upgrade() {
            window.set_settings_open(!window.get_settings_open());
        }
    }

    /// Opens the command palette, which takes the keyboard.
    fn open_palette(&self) {
        if let Some(window) = self.window.upgrade() {
            window.set_palette_open(true);
        }
    }

    /// Opens the list of shells, which takes the keyboard, when there is more than one.
    fn open_shells(&self) {
        if self.profiles.len() > 1
            && let Some(window) = self.window.upgrade()
        {
            window.set_shells_open(true);
        }
    }

    /// Changes the size of the code, which is kept like any other setting.
    fn zoom(&mut self, size: i32) {
        if let Some(window) = self.window.upgrade() {
            self.change_setting(&window, Setting::TerminalSize, size);
        }
    }

    /// Puts a letter on each link of the screen, and waits for one of them.
    fn show_link_letters(&mut self) {
        if let Some(tab) = self.tabs.get(self.active) {
            self.links = links::find(&tab.session.snapshot(false));
        }
    }

    /// Opens the link of a typed letter. Any other key only takes the letters away.
    fn choose_link(&mut self, text: &str) {
        let Some(typed) = text.chars().next() else {
            return;
        };
        if keyboard::is_modifier(typed) {
            return;
        }
        let chosen: Option<&Link> = self
            .links
            .iter()
            .find(|link: &&Link| link.letter == typed.to_ascii_lowercase());
        if let Some(link) = chosen
            && let Err(error) = links::open(&link.address)
        {
            eprintln!("Otter could not open the link: {error}");
        }
        self.links.clear();
    }

    /// Opens the panel of the saved commands, which takes the keyboard.
    fn open_history(&mut self) {
        if let Some(window) = self.window.upgrade() {
            self.history.open(&window);
            window.set_history_open(true);
        }
    }

    /// Saves the commands that ended in any tab, when the settings ask for it.
    fn save_finished(&self) {
        for tab in &self.tabs {
            for record in tab.session.take_finished() {
                if self.settings.save_history
                    && let Err(error) = history::save(record)
                {
                    eprintln!("Otter could not save the history: {error}");
                }
            }
        }
    }

    /// Selects the previous command, or the next one when `forwards`.
    fn select_block(&mut self, forwards: bool) {
        self.pending_scroll = 0;
        if let Some(tab) = self.tabs.get(self.active) {
            tab.session.select_block(forwards);
        }
    }

    /// Puts what the last command wrote in the clipboard.
    fn copy_output(&self) {
        let output: Option<String> = self
            .tabs
            .get(self.active)
            .and_then(|tab: &Tab| tab.session.last_output());
        if let Some(text) = output
            && let Err(error) = write_clipboard(text)
        {
            eprintln!("Otter could not copy: {error}");
        }
    }

    /// Opens the search bar, which takes the keyboard.
    fn open_search(&self) {
        if let Some(window) = self.window.upgrade() {
            window.set_search_open(true);
        }
    }

    /// The ranges to highlight: the places found while searching, then the selection.
    fn highlights(&self, searching: bool, scheme: &Scheme) -> Vec<Highlight> {
        let mut highlights: Vec<Highlight> = Vec::new();
        if searching {
            highlights.extend(self.search.matches().map(
                |(range, current): ((Position, Position), bool)| {
                    let color: Rgb = if current {
                        scheme.selection
                    } else {
                        scheme.found
                    };
                    (range, color)
                },
            ));
        }
        highlights.extend(
            self.marked()
                .map(|range: (Position, Position)| (range, scheme.selection)),
        );
        highlights
    }

    /// Shows the tab some places away, going around the ends.
    fn step_tab(&mut self, places: isize) {
        let count: isize = self.tabs.len() as isize;
        if count > 0 {
            self.active = (self.active as isize + places).rem_euclid(count) as usize;
            self.selecting = false;
        }
    }

    /// Place of a tab, if it is still open.
    fn index_of(&self, id: i32) -> Option<usize> {
        self.tabs.iter().position(|tab: &Tab| tab.id == id)
    }

    /// Saves the settings and shows them.
    fn keep_settings(&self, window: &AppWindow) {
        if let Err(error) = self.settings.save() {
            eprintln!("Otter could not save the settings: {error}");
        }
        appearance::show(window, &self.settings, &self.fonts, &self.profiles);
    }

    /// Gives the renderer the font of the settings.
    fn apply_font(&mut self) {
        let size: f32 = self.settings.terminal_size as f32;
        self.renderer.set_font(&self.settings.terminal_font, size);
    }

    /// Moves the view of the active tab some lines towards the past.
    fn scroll(&self, lines: isize) {
        if let Some(tab) = self.tabs.get(self.active) {
            tab.session.scroll(lines);
        }
    }

    /// Sends a key to the shell, which ends the selection.
    fn type_key(&mut self, text: &str, modifiers: Modifiers) {
        let Some(tab) = self.tabs.get_mut(self.active) else {
            return;
        };
        let application_cursor: bool = tab.session.application_cursor_keys();
        let bytes: Vec<u8> = keyboard::encode(text, modifiers, application_cursor);
        if !bytes.is_empty() {
            tab.selection = None;
            tab.session.send(&bytes);
        }
    }

    /// The marked cells, if the mouse marked any.
    fn marked(&self) -> Option<(Position, Position)> {
        self.tabs
            .get(self.active)?
            .selection
            .filter(|selection: &Selection| !selection.is_empty())
            .map(|selection: Selection| selection.range())
    }

    /// Puts the marked text in the clipboard and ends the selection.
    fn copy(&mut self) {
        if let Some((start, end)) = self.marked()
            && let Some(tab) = self.tabs.get_mut(self.active)
        {
            let text: String = tab.session.text_between(start, end);
            if let Err(error) = write_clipboard(text) {
                eprintln!("Otter could not copy: {error}");
            }
            tab.selection = None;
        }
    }

    /// Sends the text of the clipboard to the shell.
    fn paste(&mut self) {
        match Clipboard::new().and_then(|mut clipboard: Clipboard| clipboard.get_text()) {
            Ok(text) => self.send_pasted(text),
            Err(error) => eprintln!("Otter could not paste: {error}"),
        }
    }

    /// Sends a text to the shell of the active tab, asking first when it would run several
    /// lines.
    fn send_pasted(&mut self, text: String) {
        let Some(tab) = self.tabs.get(self.active) else {
            return;
        };
        if tab.session.paste_runs_lines(&text) {
            let id: i32 = tab.id;
            self.ask_to_paste(id, text);
        } else {
            tab.session.paste(&text);
        }
    }

    /// Holds a text and shows its start in the warning.
    fn ask_to_paste(&mut self, id: i32, text: String) {
        if let Some(window) = self.window.upgrade() {
            let mut preview: Vec<&str> = text.lines().take(PREVIEW_LINES).collect();
            if text.lines().count() > PREVIEW_LINES {
                preview.push("…");
            }
            window.set_paste_preview(preview.join("\n").into());
            window.set_paste_lines(text.lines().count() as i32);
            window.set_paste_open(true);
            self.held_paste = Some((id, text));
        }
    }

    /// Moves the view a page towards the past, or towards the present when negative.
    fn scroll_page(&self, direction: isize) {
        let page: isize = self.size.1.saturating_sub(1).max(1) as isize;
        self.scroll(direction * page);
    }

    /// The cell under a point of the terminal.
    fn position_at(&self, x: f32, y: f32) -> Position {
        let cell: CellSize = self.renderer.cell();
        let column: usize = (x / cell.width).max(0.0) as usize;
        let row: usize = (y / cell.height).max(0.0) as usize;
        let last: usize = self.line_numbers.len().saturating_sub(1);
        Position {
            line: self.line_numbers.get(row.min(last)).copied().unwrap_or(0),
            column: column.min(self.size.0 - 1),
        }
    }

    /// Resizes the shells when the number of cells that fit changes.
    fn fit_grid(&mut self, width: f32, height: f32) {
        let cell: CellSize = self.renderer.cell();
        let columns: usize = (width / cell.width).max(1.0) as usize;
        let rows: usize = (height / cell.height).max(1.0) as usize;
        if (columns, rows) == self.size {
            return;
        }
        self.size = (columns, rows);
        for tab in &self.tabs {
            if let Err(error) = tab.session.resize(columns, rows) {
                eprintln!("Otter could not resize a shell: {error}");
            }
        }
    }
}

/// Starts the shell of a tab, which asks the window to redraw and closes the tab on exit.
fn start_session(
    launch: &Launch,
    id: i32,
    (columns, rows): (usize, usize),
    window: &Weak<AppWindow>,
    pending: &Arc<AtomicBool>,
) -> Result<Session, Box<dyn Error>> {
    let changed: Weak<AppWindow> = window.clone();
    let exited: Weak<AppWindow> = window.clone();
    let pending: Arc<AtomicBool> = Arc::clone(pending);
    let session: Session = Session::start(
        launch,
        columns,
        rows,
        move || request_refresh(&changed, &pending),
        move || {
            let _ =
                exited.upgrade_in_event_loop(move |window: AppWindow| window.invoke_tab_closed(id));
        },
    )
    .map_err(|error: Box<dyn Error + Send + Sync>| error.to_string())?;
    Ok(session)
}

/// Shows the console of a tab with the callbacks of `start_session`.
fn adopt_session(
    handoff: Handoff,
    id: i32,
    (columns, rows): (usize, usize),
    window: &Weak<AppWindow>,
    pending: &Arc<AtomicBool>,
) -> Result<Session, Box<dyn Error>> {
    let changed: Weak<AppWindow> = window.clone();
    let exited: Weak<AppWindow> = window.clone();
    let pending: Arc<AtomicBool> = Arc::clone(pending);
    let session: Session = Session::adopt(
        handoff,
        columns,
        rows,
        move || request_refresh(&changed, &pending),
        move || {
            let _ =
                exited.upgrade_in_event_loop(move |window: AppWindow| window.invoke_tab_closed(id));
        },
    )
    .map_err(|error: Box<dyn Error + Send + Sync>| error.to_string())?;
    Ok(session)
}

/// Asks for one redraw on the interface thread, unless one is already waiting.
pub fn request_refresh(window: &Weak<AppWindow>, pending: &AtomicBool) {
    if !pending.swap(true, Ordering::SeqCst) {
        let _ = window.upgrade_in_event_loop(refresh_when_due);
    }
}

/// Redraws now, or once a frame has passed since the last redraw that a shell asked for, so
/// that a flood of output is not drawn more often than it can be seen.
fn refresh_when_due(window: AppWindow) {
    thread_local! {
        static LAST: std::cell::Cell<Option<Instant>> = const { std::cell::Cell::new(None) };
    }
    let wait: Duration = LAST.get().map_or(Duration::ZERO, |last: Instant| {
        FRAME.saturating_sub(last.elapsed())
    });
    if wait.is_zero() {
        LAST.set(Some(Instant::now()));
        window.invoke_refresh();
        return;
    }
    let weak: Weak<AppWindow> = window.as_weak();
    slint::Timer::single_shot(wait, move || {
        if let Some(window) = weak.upgrade() {
            LAST.set(Some(Instant::now()));
            window.invoke_refresh();
        }
    });
}

/// Puts a text in the clipboard, when there is one.
fn copy_text(text: Option<String>) {
    if let Some(text) = text
        && let Err(error) = write_clipboard(text)
    {
        eprintln!("Otter could not copy: {error}");
    }
}

/// Puts a text in the clipboard.
fn write_clipboard(text: String) -> Result<(), Box<dyn Error>> {
    Clipboard::new()?.set_text(text)?;
    Ok(())
}

/// A duration as the terminal and the history write it.
pub fn describe_duration(duration: Duration) -> String {
    let seconds: u64 = duration.as_secs();
    match seconds {
        0..60 => format!("{:.1} s", duration.as_secs_f32()),
        60..3600 => format!("{} min {} s", seconds / 60, seconds % 60),
        _ => format!("{} h {} min", seconds / 3600, seconds % 3600 / 60),
    }
}

/// Writes how long the commands took at the end of their prompts.
fn show_durations(window: &AppWindow, snapshot: &Snapshot, cell: CellSize) {
    let labels: Vec<DurationLabel> = snapshot
        .durations
        .iter()
        .map(|(row, duration): &(usize, Duration)| DurationLabel {
            top: *row as f32 * cell.height,
            text: describe_duration(*duration).into(),
        })
        .collect();
    window.set_durations(ModelRc::new(VecModel::from(labels)));
}

/// Marks the rows of the commands that failed, beside the terminal.
fn show_failures(window: &AppWindow, snapshot: &Snapshot, cell: CellSize) {
    let tops: Vec<f32> = snapshot
        .failed_rows
        .iter()
        .map(|row: &usize| *row as f32 * cell.height)
        .collect();
    window.set_failed_rows(ModelRc::new(VecModel::from(tops)));
    window.set_row_height(cell.height);
}

/// Writes the letter of each link that is on the visible lines.
fn show_links(window: &AppWindow, links: &[Link], snapshot: &Snapshot, cell: CellSize) {
    let labels: Vec<LinkLabel> = links
        .iter()
        .filter_map(|link: &Link| {
            let row: usize = snapshot.numbers.binary_search(&link.start.line).ok()?;
            Some(LinkLabel {
                left: link.start.column as f32 * cell.width,
                top: row as f32 * cell.height,
                letter: link.letter.to_string().into(),
            })
        })
        .collect();
    window.set_link_labels(ModelRc::new(VecModel::from(labels)));
}

/// Marks the rows of the selected command and says what is folded.
fn show_blocks(window: &AppWindow, snapshot: &Snapshot, cell: CellSize) {
    let tops: Vec<f32> = snapshot
        .selected_rows
        .iter()
        .map(|row: &usize| *row as f32 * cell.height)
        .collect();
    window.set_selected_rows(ModelRc::new(VecModel::from(tops)));
    let folds: Vec<DurationLabel> = snapshot
        .folds
        .iter()
        .map(|(row, lines): &(usize, usize)| DurationLabel {
            top: *row as f32 * cell.height,
            text: format!("⋯ {lines} lines").into(),
        })
        .collect();
    window.set_folds(ModelRc::new(VecModel::from(folds)));
}

/// Places the cursor over its cell with its shape.
fn show_cursor(window: &AppWindow, snapshot: &Snapshot, cell: CellSize) {
    let column: usize = snapshot.cursor_column;
    let row: usize = snapshot.cursor_row;
    let columns: f32 = f32::from(snapshot.lines[row][column].width.max(1));
    let left: f32 = column as f32 * cell.width;
    let top: f32 = row as f32 * cell.height;
    let (top, width, height): (f32, f32, f32) = match snapshot.cursor_shape {
        CursorShape::Block => (top, columns * cell.width, cell.height),
        CursorShape::Underline => (top + cell.height - 2.0, columns * cell.width, 2.0),
        CursorShape::Bar => (top, 2.0, cell.height),
    };
    window.set_cursor_shown(snapshot.cursor_visible);
    window.set_cursor_x(left);
    window.set_cursor_y(top);
    window.set_cursor_width(width);
    window.set_cursor_height(height);
}
