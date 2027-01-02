//! Otter, a terminal emulator for Windows.

#![windows_subsystem = "windows"]

mod app;
mod appearance;
mod arguments;
mod background;
mod colors;
mod elevation;
mod fade;
mod folder_picker;
mod fonts;
mod handoff;
mod history;
mod hotkey;
mod integration;
mod keyboard;
mod layout;
mod links;
mod palette;
mod profiles;
mod quads;
mod renderer;
mod search;
mod selection;
mod settings;
mod shell_integration;
mod tabs;
mod themes;
mod toolbar;
mod update;

use std::cell::RefCell;
use std::ffi::OsString;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;

use app::{FirstTab, Terminal, request_refresh};
use arguments::{Options, Request};
use hotkey::Shortcut;
use keyboard::Modifiers;
use reef_core::{App, install};
use renderer::Renderer;
use slint::wgpu_30::{WGPUConfiguration, wgpu};
use slint::winit_030::WinitWindowAccessor;
use slint::winit_030::winit::dpi::{PhysicalPosition, PhysicalSize};
use slint::winit_030::winit::window::Window as WinitWindow;
use slint::{ComponentHandle, GraphicsAPI, RenderingState, SharedString, Weak};

slint::include_modules!();

/// Otter as Reef needs to know it to install and update it.
const APP: App = App {
    name: "Otter",
    executable: "otter.exe",
    repository: "nullbyte6/otter",
};

/// Failure that stops Otter.
type Failure = Box<dyn std::error::Error>;

/// Terminal shared by the callbacks of the window.
type Shared = Rc<RefCell<Option<Terminal>>>;

/// Opens the window and runs until the shell ends or the window closes.
fn main() -> Result<(), Failure> {
    unsafe { install::remove_download(&APP) };
    let Some(first) = first_tab() else {
        return Ok(());
    };
    slint::BackendSelector::new()
        .require_wgpu_30(WGPUConfiguration::default())
        .select()?;
    load_console_host();
    let window: AppWindow = AppWindow::new()?;
    let terminal: Shared = Rc::new(RefCell::new(None));
    let pending: Arc<AtomicBool> = Arc::new(AtomicBool::new(false));

    connect_keyboard(&window, &terminal);
    connect_mouse(&window, &terminal);
    connect_tabs(&window, &terminal);
    connect_settings(&window, &terminal);
    connect_profiles(&window, &terminal);
    connect_search(&window, &terminal);
    connect_paste(&window, &terminal);
    connect_history(&window, &terminal);
    connect_palette(&window, &terminal);
    reef_core::update::remove_replaced();
    update::connect(&window);
    integration::connect(&window);
    hotkey::connect(&window);
    toolbar::connect(&window);
    appearance::preview(&window);
    connect_drawing(&window, &terminal, &pending);
    start_on_setup(&window, &terminal, &pending, first)?;

    window.run()?;
    Ok(())
}

/// What the arguments ask the first tab to show: the console that Windows started Otter
/// for or a shell. Nothing when they asked for no window or the awaited console never
/// arrived. Arguments that cannot be followed end the program.
fn first_tab() -> Option<FirstTab> {
    let request: Result<Request, String> =
        arguments::parse(std::env::args_os().skip(1)).and_then(check_profile);
    match request {
        Ok(Request::Open(_)) if install::hand_over(&APP) => None,
        Ok(Request::Open(options)) if options.admin && !elevation::is_elevated() => {
            open_elevated(options.folder);
            None
        }
        Ok(Request::Open(options)) => Some(FirstTab::Shell(options)),
        Ok(Request::Handoff) => {
            enter_user_folder();
            handoff::receive().map(FirstTab::Console)
        }
        Ok(Request::Listen) => {
            enter_user_folder();
            background::listen();
            None
        }
        Ok(Request::Print(text)) => {
            arguments::print(&text);
            None
        }
        Err(message) => {
            arguments::print_error(&message);
            std::process::exit(2)
        }
    }
}

/// Starts Otter again as administrator, with the same arguments. The folder is repeated
/// as an absolute one, since the new Otter may start somewhere else.
fn open_elevated(folder: Option<PathBuf>) {
    let mut arguments: Vec<OsString> = std::env::args_os().skip(1).collect();
    if let Some(folder) = folder.and_then(|path: PathBuf| std::path::absolute(path).ok()) {
        arguments.push("--folder".into());
        arguments.push(folder.into_os_string());
    }
    if let Err(error) = elevation::start_elevated(&arguments) {
        arguments::print_error(&format!(
            "Windows did not start it as administrator: {error}"
        ));
        std::process::exit(2)
    }
}

/// Refuses a shell or a sandbox that is not on this computer while it can still be told to
/// the caller.
fn check_profile(request: Request) -> Result<Request, String> {
    if arguments::sandbox().is_some() && !profiles::is_on_path(profiles::SANDBOX_PROGRAM) {
        return Err("--safe needs Pangolin on the PATH".to_string());
    }
    if let Request::Open(Options {
        profile: Some(name),
        ..
    }) = &request
        && profiles::position(&profiles::detect(), name).is_none()
    {
        return Err(format!("there is no shell called {name}"));
    }
    Ok(request)
}

/// Leaves the folder of Windows, where COM starts programs, for the one of the user.
fn enter_user_folder() {
    if let Some(home) = dirs::home_dir()
        && let Err(error) = std::env::set_current_dir(home)
    {
        eprintln!("Otter could not enter the user folder: {error}");
    }
}

/// Loads the pseudoconsole that Otter carries, from its folder of the user.
fn load_console_host() {
    let Some(folder) = dirs::home_dir().map(|home: PathBuf| home.join(".otter").join("conpty"))
    else {
        return;
    };
    if let Err(error) = otter_core::use_carried_console(&folder) {
        eprintln!("Otter uses the console of Windows, as its own did not load: {error}");
    }
}

/// Maximizes the window on the next turn of the event loop, centering it first for when it
/// is restored.
fn maximize(window: &Weak<AppWindow>) {
    let weak: Weak<AppWindow> = window.clone();
    slint::Timer::single_shot(Duration::ZERO, move || {
        if let Some(window) = weak.upgrade() {
            window.window().with_winit_window(|shown: &WinitWindow| {
                background::mark(shown);
                center(shown);
                shown.set_maximized(true);
            });
        }
    });
}

/// Moves a window to the middle of its monitor.
fn center(window: &WinitWindow) {
    if let Some(monitor) = window.current_monitor() {
        let screen: PhysicalSize<u32> = monitor.size();
        let size: PhysicalSize<u32> = window.outer_size();
        let corner: PhysicalPosition<i32> = monitor.position();
        window.set_outer_position(PhysicalPosition::new(
            corner.x + (screen.width.saturating_sub(size.width) / 2) as i32,
            corner.y + (screen.height.saturating_sub(size.height) / 2) as i32,
        ));
    }
}

/// Runs an action on the terminal, once it exists, and shows what it changed.
fn act(window: &Weak<AppWindow>, terminal: &Shared, action: impl FnOnce(&mut Terminal)) {
    if let Some(terminal) = terminal.borrow_mut().as_mut() {
        action(terminal);
    }
    if let Some(window) = window.upgrade() {
        window.invoke_refresh();
    }
}

/// Hands what is typed to the terminal.
fn connect_keyboard(window: &AppWindow, terminal: &Shared) {
    let weak: Weak<AppWindow> = window.as_weak();
    let terminal: Shared = Rc::clone(terminal);
    window.on_key_typed(
        move |text: SharedString, control: bool, alt: bool, shift: bool| {
            let modifiers: Modifiers = Modifiers {
                control,
                alt,
                shift,
            };
            act(&weak, &terminal, |terminal: &mut Terminal| {
                terminal.press(&text, modifiers);
            });
        },
    );
}

/// Hands the buttons and the wheel of the mouse to the terminal.
fn connect_mouse(window: &AppWindow, terminal: &Shared) {
    let weak: Weak<AppWindow> = window.as_weak();
    let shared: Shared = Rc::clone(terminal);
    window.on_pressed(move |x: f32, y: f32| {
        act(&weak, &shared, |terminal: &mut Terminal| {
            terminal.start_selection(x, y);
        });
    });
    let weak: Weak<AppWindow> = window.as_weak();
    let shared: Shared = Rc::clone(terminal);
    window.on_dragged(move |x: f32, y: f32| {
        act(&weak, &shared, |terminal: &mut Terminal| {
            terminal.extend_selection(x, y);
        });
    });
    let weak: Weak<AppWindow> = window.as_weak();
    let shared: Shared = Rc::clone(terminal);
    window.on_released(move || act(&weak, &shared, Terminal::end_selection));
    let weak: Weak<AppWindow> = window.as_weak();
    let shared: Shared = Rc::clone(terminal);
    window.on_right_clicked(move || act(&weak, &shared, Terminal::copy_or_paste));
    let weak: Weak<AppWindow> = window.as_weak();
    let shared: Shared = Rc::clone(terminal);
    window.on_wheeled(move |delta: f32| {
        act(&weak, &shared, |terminal: &mut Terminal| {
            terminal.wheel(delta)
        });
    });
}

/// Opens, shows and closes tabs from the tab bar and when a shell ends.
fn connect_tabs(window: &AppWindow, terminal: &Shared) {
    let weak: Weak<AppWindow> = window.as_weak();
    let shared: Shared = Rc::clone(terminal);
    window.on_tab_opened(move || {
        act(&weak, &shared, |terminal: &mut Terminal| {
            if let Err(error) = terminal.open_tab() {
                eprintln!("Otter could not open a tab: {error}");
            }
        });
    });
    let weak: Weak<AppWindow> = window.as_weak();
    let shared: Shared = Rc::clone(terminal);
    window.on_tab_selected(move |id: i32| {
        act(&weak, &shared, |terminal: &mut Terminal| {
            terminal.select_tab(id);
        });
    });
    let weak: Weak<AppWindow> = window.as_weak();
    let shared: Shared = Rc::clone(terminal);
    window.on_tab_closed(move |id: i32| {
        act(&weak, &shared, |terminal: &mut Terminal| {
            terminal.close_tab(id);
        });
    });
    let weak: Weak<AppWindow> = window.as_weak();
    let shared: Shared = Rc::clone(terminal);
    window.on_tab_gone(move |id: i32| {
        act(&weak, &shared, |terminal: &mut Terminal| {
            terminal.forget_tab(id);
        });
    });
}

/// Applies what the settings panel changes and moves the smooth scroll.
fn connect_settings(window: &AppWindow, terminal: &Shared) {
    let weak: Weak<AppWindow> = window.as_weak();
    let shared: Shared = Rc::clone(terminal);
    window.on_setting_changed(move |setting: Setting, value: i32| {
        let Some(window) = weak.upgrade() else {
            return;
        };
        act(&weak, &shared, |terminal: &mut Terminal| {
            terminal.change_setting(&window, setting, value);
        });
    });
    let weak: Weak<AppWindow> = window.as_weak();
    let shared: Shared = Rc::clone(terminal);
    window.global::<GlobalShortcut>().on_chosen(
        move |windows: bool, control: bool, alt: bool, shift: bool, key: i32| {
            let Some(window) = weak.upgrade() else {
                return;
            };
            let shortcut: Shortcut = Shortcut {
                windows,
                control,
                alt,
                shift,
                key: key as u16,
            };
            act(&weak, &shared, |terminal: &mut Terminal| {
                terminal.set_global_shortcut(&window, shortcut);
            });
        },
    );
    let weak: Weak<AppWindow> = window.as_weak();
    let shared: Shared = Rc::clone(terminal);
    window.on_scroll_step(move || act(&weak, &shared, Terminal::scroll_step));
}

/// Opens tabs with a chosen shell and changes the folders where the shells start.
fn connect_profiles(window: &AppWindow, terminal: &Shared) {
    let weak: Weak<AppWindow> = window.as_weak();
    let shared: Shared = Rc::clone(terminal);
    window.on_profile_chosen(move |index: i32| {
        act(&weak, &shared, |terminal: &mut Terminal| {
            if let Err(error) = terminal.open_profile(index.max(0) as usize) {
                eprintln!("Otter could not open a tab: {error}");
            }
        });
    });
    let weak: Weak<AppWindow> = window.as_weak();
    let shared: Shared = Rc::clone(terminal);
    window.on_folder_requested(move |index: i32| {
        let Some(window) = weak.upgrade() else {
            return;
        };
        let weak: Weak<AppWindow> = weak.clone();
        let shared: Shared = Rc::clone(&shared);
        folder_picker::pick(&window, move |folder: PathBuf| {
            keep_folder(&weak, &shared, index, Some(folder));
        });
    });
    let weak: Weak<AppWindow> = window.as_weak();
    let shared: Shared = Rc::clone(terminal);
    window.on_folder_reset(move |index: i32| keep_folder(&weak, &shared, index, None));
}

/// Gives the terminal the folder where a shell starts.
fn keep_folder(window: &Weak<AppWindow>, terminal: &Shared, index: i32, folder: Option<PathBuf>) {
    let Some(opened) = window.upgrade() else {
        return;
    };
    act(window, terminal, |terminal: &mut Terminal| {
        terminal.set_start_folder(&opened, index.max(0) as usize, folder);
    });
}

/// Hands what the search bar asks to the terminal.
fn connect_search(window: &AppWindow, terminal: &Shared) {
    let weak: Weak<AppWindow> = window.as_weak();
    let shared: Shared = Rc::clone(terminal);
    window.on_search_edited(move |query: SharedString| {
        act(&weak, &shared, |terminal: &mut Terminal| {
            terminal.look_for(&query);
        });
    });
    let weak: Weak<AppWindow> = window.as_weak();
    let shared: Shared = Rc::clone(terminal);
    window.on_search_stepped(move |places: i32| {
        act(&weak, &shared, |terminal: &mut Terminal| {
            terminal.step_search(places as isize);
        });
    });
}

/// Hands the answer of the paste warning to the terminal.
fn connect_paste(window: &AppWindow, terminal: &Shared) {
    let weak: Weak<AppWindow> = window.as_weak();
    let shared: Shared = Rc::clone(terminal);
    window.on_paste_answered(move |accepted: bool| {
        act(&weak, &shared, |terminal: &mut Terminal| {
            terminal.answer_paste(accepted);
        });
    });
}

/// Hands what the command palette asks to the terminal.
fn connect_palette(window: &AppWindow, terminal: &Shared) {
    let weak: Weak<AppWindow> = window.as_weak();
    let shared: Shared = Rc::clone(terminal);
    window.on_palette_searched(move |query: SharedString| {
        if let Some(window) = weak.upgrade() {
            act(&weak, &shared, |terminal: &mut Terminal| {
                terminal.search_palette(&window, &query);
            });
        }
    });
    let weak: Weak<AppWindow> = window.as_weak();
    let shared: Shared = Rc::clone(terminal);
    window.on_palette_run(move |index: i32| {
        if let Some(window) = weak.upgrade() {
            act(&weak, &shared, |terminal: &mut Terminal| {
                terminal.run_palette(&window, index);
            });
        }
    });
    let weak: Weak<AppWindow> = window.as_weak();
    let shared: Shared = Rc::clone(terminal);
    window.on_palette_adjusted(move |index: i32, places: i32| {
        if let Some(window) = weak.upgrade() {
            act(&weak, &shared, |terminal: &mut Terminal| {
                terminal.adjust_palette(&window, index, places);
            });
        }
    });
    let weak: Weak<AppWindow> = window.as_weak();
    let shared: Shared = Rc::clone(terminal);
    window.on_palette_colored(move |index: i32, digits: SharedString| {
        if let Some(window) = weak.upgrade() {
            act(&weak, &shared, |terminal: &mut Terminal| {
                terminal.color_palette(&window, index, &digits);
            });
        }
    });
}

/// Hands what the history panel asks to the terminal.
fn connect_history(window: &AppWindow, terminal: &Shared) {
    let weak: Weak<AppWindow> = window.as_weak();
    let shared: Shared = Rc::clone(terminal);
    window.on_history_filtered(move |query: SharedString, failed_only: bool| {
        if let Some(window) = weak.upgrade() {
            act(&weak, &shared, |terminal: &mut Terminal| {
                terminal.filter_history(&window, &query, failed_only);
            });
        }
    });
    let weak: Weak<AppWindow> = window.as_weak();
    let shared: Shared = Rc::clone(terminal);
    window.on_history_picked(move |index: i32| {
        if let Some(window) = weak.upgrade() {
            act(&weak, &shared, |terminal: &mut Terminal| {
                terminal.select_history(&window, index);
            });
        }
    });
    let weak: Weak<AppWindow> = window.as_weak();
    let shared: Shared = Rc::clone(terminal);
    window.on_history_inserted(move || {
        if let Some(window) = weak.upgrade() {
            act(&weak, &shared, |terminal: &mut Terminal| {
                terminal.insert_history(&window);
            });
        }
    });
    let weak: Weak<AppWindow> = window.as_weak();
    let shared: Shared = Rc::clone(terminal);
    window.on_history_copied(move || {
        act(&weak, &shared, |terminal: &mut Terminal| {
            terminal.copy_history()
        });
    });
}

/// Redraws when the shell draws or the window changes size.
fn connect_drawing(window: &AppWindow, terminal: &Shared, pending: &Arc<AtomicBool>) {
    let weak: Weak<AppWindow> = window.as_weak();
    let shared: Shared = Rc::clone(terminal);
    let flag: Arc<AtomicBool> = Arc::clone(pending);
    window.on_refresh(move || {
        flag.store(false, Ordering::SeqCst);
        if let (Some(window), Some(terminal)) = (weak.upgrade(), shared.borrow_mut().as_mut()) {
            terminal.draw(&window);
        }
    });

    let weak: Weak<AppWindow> = window.as_weak();
    window.on_resized(move || {
        if let Some(window) = weak.upgrade() {
            window.invoke_refresh();
        }
    });
}

/// Prepares the renderer, away from the interface so that it keeps moving, as soon as
/// Slint hands over its graphics device, and then opens the first tab.
fn start_on_setup(
    window: &AppWindow,
    terminal: &Shared,
    pending: &Arc<AtomicBool>,
    first: FirstTab,
) -> Result<(), Failure> {
    let weak: Weak<AppWindow> = window.as_weak();
    let (sender, receiver): (Sender<Renderer>, Receiver<Renderer>) = mpsc::channel();
    open_when_ready(window, terminal, pending, receiver, first);
    window.window().set_rendering_notifier(
        move |state: RenderingState, api: &GraphicsAPI<'_>| {
            let (RenderingState::RenderingSetup, GraphicsAPI::WGPU30 { device, queue, .. }) =
                (state, api)
            else {
                return;
            };
            maximize(&weak);
            prepare_renderer(weak.clone(), device.clone(), queue.clone(), sender.clone());
        },
    )?;
    Ok(())
}

/// Builds the renderer on another thread, which takes reading every installed font.
fn prepare_renderer(
    window: Weak<AppWindow>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    sender: Sender<Renderer>,
) {
    std::thread::spawn(move || {
        if sender.send(Renderer::new(device, queue)).is_ok() {
            let _ =
                window.upgrade_in_event_loop(|window: AppWindow| window.invoke_renderer_ready());
        }
    });
}

/// Opens the first tab once the renderer arrives.
fn open_when_ready(
    window: &AppWindow,
    terminal: &Shared,
    pending: &Arc<AtomicBool>,
    receiver: Receiver<Renderer>,
    first: FirstTab,
) {
    let weak: Weak<AppWindow> = window.as_weak();
    let terminal: Shared = Rc::clone(terminal);
    let pending: Arc<AtomicBool> = Arc::clone(pending);
    let first: RefCell<Option<FirstTab>> = RefCell::new(Some(first));
    window.on_renderer_ready(move || {
        let Ok(renderer) = receiver.try_recv() else {
            return;
        };
        let first: FirstTab = first
            .take()
            .unwrap_or_else(|| FirstTab::Shell(Options::default()));
        match Terminal::new(renderer, weak.clone(), Arc::clone(&pending), first) {
            Ok(opened) => {
                *terminal.borrow_mut() = Some(opened);
                request_refresh(&weak, &pending);
            }
            Err(error) => {
                eprintln!("Otter could not start the shell: {error}");
                let _ = slint::quit_event_loop();
            }
        }
    });
}
