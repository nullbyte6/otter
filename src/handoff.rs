//! The COM server that Windows calls to hand a console over to Otter, its default
//! terminal. Windows starts Otter for it with `-Embedding`.

#![allow(clippy::too_many_arguments)]

use std::ffi::c_void;
use std::io::{self, PipeReader, PipeWriter};
use std::os::windows::io::{BorrowedHandle, IntoRawHandle, OwnedHandle};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;

use otter_core::Handoff;
use windows::Win32::Foundation::{CLASS_E_NOAGGREGATION, E_FAIL, HANDLE, S_OK};
use windows::Win32::System::Com::{
    CLSCTX_LOCAL_SERVER, COINIT_MULTITHREADED, CoInitializeEx, CoRegisterClassObject,
    IClassFactory, IClassFactory_Impl, REGCLS_SINGLEUSE,
};
use windows_core::{BOOL, BSTR, GUID, HRESULT, IUnknown, IUnknown_Vtbl, Interface, Ref};

/// Class of the server of Otter, which the registry leads to its executable.
pub const CLASS: GUID = GUID::from_u128(0x7d0c4b6e_2f1a_4c59_9b3d_5a8e1f6c2d94);

/// Longest wait for the console after Windows started Otter for it.
const WAIT: Duration = Duration::from_secs(30);

/// Start of the description that comes with a console, `TERMINAL_STARTUP_INFO`.
#[repr(C)]
struct StartupInfo {
    title: BSTR,
}

/// The interface of Windows Terminal through which a console host hands over a console.
#[windows_core::interface("6F23DA90-15C5-4203-9DB0-64E73F1B1B00")]
unsafe trait ITerminalHandoff3: IUnknown {
    /// Gives the host the ends of the pipes that it reads and writes, and takes its
    /// handles, which are only lent for the length of the call.
    unsafe fn establish_pty_handoff(
        &self,
        input: *mut HANDLE,
        output: *mut HANDLE,
        signal: HANDLE,
        reference: HANDLE,
        server: HANDLE,
        client: HANDLE,
        startup: *const StartupInfo,
    ) -> HRESULT;
}

/// Receives one console.
#[windows_core::implement(ITerminalHandoff3)]
struct Server {
    sender: Sender<Handoff>,
}

impl ITerminalHandoff3_Impl for Server_Impl {
    /// Keeps the console for the window of Otter.
    unsafe fn establish_pty_handoff(
        &self,
        input: *mut HANDLE,
        output: *mut HANDLE,
        signal: HANDLE,
        _reference: HANDLE,
        server: HANDLE,
        _client: HANDLE,
        startup: *const StartupInfo,
    ) -> HRESULT {
        let title: String = unsafe { startup.as_ref() }
            .map(|info: &StartupInfo| info.title.to_string())
            .unwrap_or_default();
        match unsafe { connect(signal, server, title) } {
            Ok((handoff, host_input, host_output)) => {
                unsafe {
                    *input = HANDLE(host_input.into_raw_handle());
                    *output = HANDLE(host_output.into_raw_handle());
                }
                match self.sender.send(handoff) {
                    Ok(()) => S_OK,
                    Err(_) => E_FAIL,
                }
            }
            Err(_) => E_FAIL,
        }
    }
}

/// Creates the pipes of a console and copies the handles of its host. Returns what the
/// terminal keeps, then the ends that the host reads and writes.
unsafe fn connect(
    signal: HANDLE,
    server: HANDLE,
    title: String,
) -> io::Result<(Handoff, PipeReader, PipeWriter)> {
    let (host_input, input): (PipeReader, PipeWriter) = io::pipe()?;
    let (output, host_output): (PipeReader, PipeWriter) = io::pipe()?;
    let handoff: Handoff = Handoff {
        input,
        output,
        signal: unsafe { copy(signal)? },
        host: unsafe { copy(server)? },
        title,
    };
    Ok((handoff, host_input, host_output))
}

/// A handle of our own for one that is only lent.
unsafe fn copy(handle: HANDLE) -> io::Result<OwnedHandle> {
    unsafe { BorrowedHandle::borrow_raw(handle.0) }.try_clone_to_owned()
}

/// Creates the server when Windows asks for it.
#[windows_core::implement(IClassFactory)]
struct Factory {
    sender: Sender<Handoff>,
}

impl IClassFactory_Impl for Factory_Impl {
    /// A new server, as the interface that was asked for.
    fn CreateInstance(
        &self,
        outer: Ref<'_, IUnknown>,
        interface: *const GUID,
        object: *mut *mut c_void,
    ) -> windows_core::Result<()> {
        if outer.is_some() {
            return Err(CLASS_E_NOAGGREGATION.into());
        }
        let server: IUnknown = Server {
            sender: self.sender.clone(),
        }
        .into();
        unsafe { server.query(interface, object).ok() }
    }

    /// The server lives as long as Otter.
    fn LockServer(&self, _lock: BOOL) -> windows_core::Result<()> {
        Ok(())
    }
}

/// Waits for the console that Windows started Otter for.
pub fn receive() -> Option<Handoff> {
    let (sender, receiver): (Sender<Handoff>, Receiver<Handoff>) = mpsc::channel();
    thread::spawn(move || {
        if let Err(error) = serve(sender) {
            eprintln!("Otter could not receive the console: {error}");
            return;
        }
        loop {
            thread::park();
        }
    });
    receiver.recv_timeout(WAIT).ok()
}

/// Offers the server to Windows from the current thread, which has to stay alive.
fn serve(sender: Sender<Handoff>) -> windows_core::Result<()> {
    let factory: IClassFactory = Factory { sender }.into();
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        CoRegisterClassObject(&CLASS, &factory, CLSCTX_LOCAL_SERVER, REGCLS_SINGLEUSE)?;
    }
    Ok(())
}
