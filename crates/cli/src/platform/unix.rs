use std::io;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

static INTERRUPT: OnceLock<fn() -> bool> = OnceLock::new();
static INTERRUPTED: AtomicBool = AtomicBool::new(false);

pub fn on_console_interrupt(handler: fn() -> bool) -> io::Result<()> {
    INTERRUPT
        .set(handler)
        .map_err(|_| io::Error::other("an interrupt handler is already installed"))?;
    for signal in [libc::SIGINT, libc::SIGTERM] {
        let installed =
            unsafe { libc::signal(signal, interrupted as *const () as libc::sighandler_t) };
        if installed == libc::SIG_ERR {
            return Err(io::Error::last_os_error());
        }
    }
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_millis(100));
            if INTERRUPTED.swap(false, Ordering::SeqCst) && !handler() {
                std::process::exit(130);
            }
        }
    });
    Ok(())
}

extern "C" fn interrupted(_signal: libc::c_int) {
    INTERRUPTED.store(true, Ordering::SeqCst);
}

pub fn enable_terminal_redraw() {}
