use std::ffi::c_void;
use std::fs::{File, OpenOptions};
use std::io;
use std::os::windows::io::AsRawHandle;
use std::thread::sleep;
use std::time::Duration;

const KEY_EVENT: u16 = 1;
const RULE: &str = "────";
const MARK: char = '❯';
const TEXT_COLUMN: usize = 2;
const STASH: &str = "\x13";
const LOOK_INTERVAL: Duration = Duration::from_millis(50);
const LOOKS: usize = 60;

#[repr(C)]
#[derive(Clone, Copy)]
struct KeyRecord {
    kind: u16,
    down: i32,
    repeat: u16,
    key: u16,
    scan: u16,
    unit: u16,
    control: u32,
}

#[repr(C)]
#[derive(Default)]
struct ScreenInfo {
    size: [i16; 2],
    cursor: [i16; 2],
    attributes: u16,
    window: [i16; 4],
    largest: [i16; 2],
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn FreeConsole() -> i32;
    fn AttachConsole(pid: u32) -> i32;
    fn WriteConsoleInputW(
        input: *mut c_void,
        records: *const KeyRecord,
        count: u32,
        written: *mut u32,
    ) -> i32;
    fn GetConsoleScreenBufferInfo(output: *mut c_void, info: *mut ScreenInfo) -> i32;
    fn ReadConsoleOutputCharacterW(
        output: *mut c_void,
        text: *mut u16,
        count: u32,
        from: u32,
        read: *mut u32,
    ) -> i32;
}

fn check(succeeded: i32) -> io::Result<()> {
    if succeeded == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

#[derive(Debug, PartialEq)]
struct PromptBox {
    empty: bool,
    at_start: bool,
}

fn prompt_box(rows: &[String], cursor: (usize, usize)) -> Option<PromptBox> {
    let mut rules = (0..rows.len())
        .rev()
        .filter(|row| rows[*row].starts_with(RULE));
    let below = rules.next()?;
    let first = rules.next()? + 1;
    let typed = rows[first..below].first()?.strip_prefix(MARK)?;
    Some(PromptBox {
        empty: typed.trim().is_empty() && first + 1 == below,
        at_start: cursor == (TEXT_COLUMN, first),
    })
}

struct Terminal {
    input: File,
    output: File,
}

impl Terminal {
    fn of(pid: u32) -> io::Result<Terminal> {
        unsafe { FreeConsole() };
        check(unsafe { AttachConsole(pid) })?;
        let open = |name| OpenOptions::new().read(true).write(true).open(name);
        Ok(Terminal {
            input: open("CONIN$")?,
            output: open("CONOUT$")?,
        })
    }

    fn send(&self, text: &str) -> io::Result<()> {
        let records = text
            .encode_utf16()
            .flat_map(|unit| {
                [1, 0].map(|down| KeyRecord {
                    kind: KEY_EVENT,
                    down,
                    repeat: 1,
                    key: if unit == u16::from(b'\r') { unit } else { 0 },
                    scan: 0,
                    unit,
                    control: 0,
                })
            })
            .collect::<Vec<_>>();
        let mut written = 0;
        check(unsafe {
            WriteConsoleInputW(
                self.input.as_raw_handle(),
                records.as_ptr(),
                records.len() as u32,
                &mut written,
            )
        })
    }

    fn prompt_box(&self) -> io::Result<Option<PromptBox>> {
        let mut info = ScreenInfo::default();
        check(unsafe { GetConsoleScreenBufferInfo(self.output.as_raw_handle(), &mut info) })?;
        let [_, top, _, bottom] = info.window;
        let mut rows = Vec::new();
        for row in top..=bottom {
            let mut text = vec![0; info.size[0] as usize];
            let mut read = 0;
            check(unsafe {
                ReadConsoleOutputCharacterW(
                    self.output.as_raw_handle(),
                    text.as_mut_ptr(),
                    text.len() as u32,
                    (row as u32) << 16,
                    &mut read,
                )
            })?;
            rows.push(String::from_utf16_lossy(&text[..read as usize]));
        }
        let [column, row] = info.cursor;
        Ok(prompt_box(
            &rows,
            (column as usize, row.saturating_sub(top) as usize),
        ))
    }

    fn cursor_reaches_start(&self, start: bool) -> io::Result<bool> {
        for _ in 0..LOOKS {
            if self
                .prompt_box()?
                .is_some_and(|prompt| prompt.at_start == start)
            {
                return Ok(true);
            }
            sleep(LOOK_INTERVAL);
        }
        Ok(false)
    }

    fn submit(&self, text: &str) -> io::Result<bool> {
        let Some(prompt) = self.prompt_box()? else {
            return Ok(false);
        };
        if !prompt.empty {
            self.send(STASH)?;
            sleep(LOOK_INTERVAL * 4);
            if !self.prompt_box()?.is_some_and(|prompt| prompt.at_start) {
                self.send(STASH)?;
            }
        }
        if !self.cursor_reaches_start(true)? {
            return Ok(false);
        }
        let text = text
            .chars()
            .filter(|character| !character.is_control() || matches!(character, '\n' | '\t'))
            .collect::<String>();
        self.send(&format!("\x1b[200~{text}\x1b[201~"))?;
        if !self.cursor_reaches_start(false)? {
            return Ok(false);
        }
        self.send("\r")?;
        Ok(true)
    }
}

pub fn type_prompt(claude_pid: u32, text: &str) -> bool {
    Terminal::of(claude_pid)
        .and_then(|terminal| terminal.submit(text))
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::{PromptBox, prompt_box};

    const RULE: &str = "────────────────────";

    fn seen(rows: &[&str], cursor: (usize, usize)) -> Option<(bool, bool)> {
        let rows = rows.iter().map(|row| row.to_string()).collect::<Vec<_>>();
        prompt_box(&rows, cursor).map(|PromptBox { empty, at_start }| (empty, at_start))
    }

    #[test]
    fn the_prompt_box_is_found_with_its_draft_and_cursor() {
        let status = "  auto mode on";
        for (rows, cursor, expected) in [
            (
                vec!["❯ earlier", "● Done", RULE, "❯ ", RULE, status],
                (2, 3),
                (true, true),
            ),
            (
                vec![RULE, "❯ half a thought", RULE, status],
                (16, 1),
                (false, false),
            ),
            (
                vec![RULE, "❯ half a thought", RULE, status],
                (2, 1),
                (false, true),
            ),
            (vec![RULE, "❯ one", "  two", RULE], (5, 2), (false, false)),
            (vec![RULE, "❯ ", "  two", RULE], (2, 1), (false, true)),
            (
                vec!["──── a named session ──", "❯ ", RULE],
                (2, 1),
                (true, true),
            ),
        ] {
            assert_eq!(seen(&rows, cursor), Some(expected), "{rows:?}");
        }
    }

    #[test]
    fn menus_requests_and_shell_mode_are_no_prompt_box() {
        for rows in [
            vec!["❯ earlier", "▔▔▔▔▔▔▔▔", "  Select model", "  ❯ 1. Default"],
            vec![
                RULE,
                " Bash command",
                "  rm -r out",
                " Do you want to proceed?",
                " ❯ 1. Yes",
            ],
            vec![
                RULE,
                " ☐ Colour",
                "❯ 1. Red",
                "  2. Blue",
                RULE,
                "  Chat about this",
            ],
            vec![RULE, "! ls", RULE, "  ! for shell mode"],
            vec![RULE, RULE],
            vec!["❯ "],
            vec![],
        ] {
            assert_eq!(seen(&rows, (2, 1)), None, "{rows:?}");
        }
    }
}
