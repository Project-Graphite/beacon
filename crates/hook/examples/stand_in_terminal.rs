#[cfg(windows)]
mod terminal {
    use std::ffi::c_void;
    use std::fs::OpenOptions;
    use std::os::windows::io::AsRawHandle;

    const RAW_WITH_SEQUENCES: u32 = 0x0200;
    const PROCESSED_WITH_SEQUENCES: u32 = 0x0005;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SetConsoleMode(console: *mut c_void, mode: u32) -> i32;
        fn ReadConsoleW(
            input: *mut c_void,
            text: *mut u16,
            count: u32,
            read: *mut u32,
            control: *const c_void,
        ) -> i32;
        fn WriteConsoleW(
            output: *mut c_void,
            text: *const u16,
            count: u32,
            written: *mut u32,
            reserved: *const c_void,
        ) -> i32;
    }

    pub fn run(received: &str, draft: &str, shows_a_menu: bool) {
        let open = |name| {
            OpenOptions::new()
                .read(true)
                .write(true)
                .open(name)
                .unwrap()
        };
        let (input, output) = (open("CONIN$"), open("CONOUT$"));
        assert_ne!(
            unsafe { SetConsoleMode(input.as_raw_handle(), RAW_WITH_SEQUENCES) },
            0
        );
        assert_ne!(
            unsafe { SetConsoleMode(output.as_raw_handle(), PROCESSED_WITH_SEQUENCES) },
            0
        );
        let mut keys = Vec::new();
        loop {
            let pressed = String::from_utf16_lossy(&keys)
                .replace("\x1b[200~", "")
                .replace("\x1b[201~", "");
            let (mut text, mut stash) = (draft.to_string(), String::new());
            for character in pressed.chars() {
                match character {
                    '\x13' => std::mem::swap(&mut text, &mut stash),
                    '\r' => {
                        std::fs::write(received, format!("{text}\n[{stash}]")).unwrap();
                        return;
                    }
                    typed => text.push(typed),
                }
            }
            let rule = "─".repeat(40);
            let screen = if shows_a_menu {
                format!("\x1b[2J\x1b[H{rule}\r\n  Select model\r\n❯ 1. Default")
            } else {
                format!(
                    "\x1b[2J\x1b[H● Done\r\n{rule}\r\n❯ {}\r\n{rule}\x1b[3;{}H",
                    text.replace('\n', "\r\n  "),
                    text.chars().count() + 3
                )
            };
            let units = screen.encode_utf16().collect::<Vec<_>>();
            let mut count = 0;
            unsafe {
                WriteConsoleW(
                    output.as_raw_handle(),
                    units.as_ptr(),
                    units.len() as u32,
                    &mut count,
                    std::ptr::null(),
                )
            };
            std::fs::write(format!("{received}.ready"), "").unwrap();
            let mut read = [0; 256];
            unsafe {
                ReadConsoleW(
                    input.as_raw_handle(),
                    read.as_mut_ptr(),
                    read.len() as u32,
                    &mut count,
                    std::ptr::null(),
                )
            };
            keys.extend_from_slice(&read[..count as usize]);
        }
    }
}

fn main() {
    #[cfg(windows)]
    {
        let arguments = std::env::args().collect::<Vec<_>>();
        terminal::run(&arguments[1], &arguments[2], arguments[3] == "menu");
    }
}
