use std::io;
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Instant;

pub fn open_pipe(name: &str, _deadline: Instant) -> io::Result<UnixStream> {
    UnixStream::connect(name).map_err(|error| {
        if error.kind() == io::ErrorKind::ConnectionRefused {
            io::ErrorKind::NotFound.into()
        } else {
            error
        }
    })
}

pub fn process_alive(pid: u32) -> bool {
    std::fs::read(format!("/proc/{pid}/stat")).is_ok_and(|stat| {
        String::from_utf8_lossy(&stat)
            .rsplit_once(") ")
            .is_some_and(|(_, fields)| !fields.starts_with(['Z', 'X']))
    })
}

pub fn type_prompt(_claude_pid: u32, _text: &str) -> bool {
    false
}

pub fn start_detached(executable: &Path, argument: &str) {
    let mut command = Command::new(executable);
    command
        .arg(argument)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0);
    if let Some(directory) = executable.parent() {
        command.current_dir(directory);
    }
    let _ = command.spawn();
}
