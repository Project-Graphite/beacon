use crate::focus::{Process, Window};
use beacon_protocol::Endpoint;
use std::fs::{File, Permissions, TryLockError};
use std::io::{self, PipeWriter, Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::fs::{FileTypeExt, PermissionsExt};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread::JoinHandle;
use std::time::Duration;
use tokio::net::UnixListener;

const ACCEPT_RETRY_DELAY: Duration = Duration::from_millis(100);

pub type Pipe = UnixStream;
pub type PipeStream = tokio::net::UnixStream;

pub fn random_bytes<const N: usize>() -> io::Result<[u8; N]> {
    let mut bytes = [0u8; N];
    File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    Ok(bytes)
}

pub struct InstanceLock {
    _file: File,
}

impl InstanceLock {
    pub fn acquire(home: &Path) -> io::Result<InstanceLock> {
        std::fs::set_permissions(home, Permissions::from_mode(0o700))?;
        let file = File::options()
            .create(true)
            .append(true)
            .open(home.join("core.lock"))?;
        match file.try_lock() {
            Ok(()) => Ok(InstanceLock { _file: file }),
            Err(TryLockError::WouldBlock) => Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                format!("a Beacon core is already running for {}", home.display()),
            )),
            Err(TryLockError::Error(error)) => Err(error),
        }
    }
}

pub struct PipeListener {
    listener: UnixListener,
    path: PathBuf,
}

impl PipeListener {
    pub fn bind(home: &Path, id: &str) -> io::Result<(String, Vec<PipeListener>)> {
        if let Some(previous) = Endpoint::read(home)
            && std::fs::symlink_metadata(&previous.pipe_name)
                .is_ok_and(|metadata| metadata.file_type().is_socket())
        {
            std::fs::remove_file(previous.pipe_name)?;
        }
        let path = socket_directory(home)?.join(format!("beacon-{id}.sock"));
        let pipe_name = path
            .to_str()
            .ok_or_else(|| io::Error::other("the socket path is not valid Unicode"))?
            .to_string();
        let listener = UnixListener::bind(&path).map_err(|error| {
            io::Error::new(
                error.kind(),
                format!("cannot listen on {pipe_name}: {error}"),
            )
        })?;
        std::fs::set_permissions(&path, Permissions::from_mode(0o600))?;
        Ok((pipe_name, vec![PipeListener { listener, path }]))
    }

    pub async fn accept(&mut self) -> io::Result<io::Result<PipeStream>> {
        let accepted = match self.listener.accept().await {
            Ok((client, _)) => client.peer_cred().and_then(|peer| {
                if peer.uid() == unsafe { libc::geteuid() } {
                    Ok(client)
                } else {
                    Err(io::Error::new(
                        io::ErrorKind::PermissionDenied,
                        format!("refused a connection from user {}", peer.uid()),
                    ))
                }
            }),
            Err(error) => {
                tokio::time::sleep(ACCEPT_RETRY_DELAY).await;
                Err(error)
            }
        };
        Ok(accepted)
    }
}

impl Drop for PipeListener {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

fn socket_directory(home: &Path) -> io::Result<PathBuf> {
    if let Some(runtime) = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .filter(|runtime| runtime.is_absolute() && runtime.is_dir())
    {
        return Ok(runtime);
    }
    let directory = std::path::absolute(home.join("run"))?;
    std::fs::create_dir_all(&directory)?;
    std::fs::set_permissions(&directory, Permissions::from_mode(0o700))?;
    Ok(directory)
}

pub fn open_pipe(name: &str, _timeout: Duration) -> io::Result<Pipe> {
    UnixStream::connect(name)
}

pub fn pipe_client_pid(pipe: &PipeStream) -> io::Result<u32> {
    pipe.peer_cred()?
        .pid()
        .and_then(|pid| u32::try_from(pid).ok())
        .ok_or_else(|| io::Error::other("the client has no process id"))
}

struct Stat {
    name: String,
    state: char,
    parent_pid: u32,
    started: u64,
}

fn stat(pid: u32) -> Option<Stat> {
    let bytes = std::fs::read(format!("/proc/{pid}/stat")).ok()?;
    let text = String::from_utf8_lossy(&bytes);
    let (head, fields) = text.rsplit_once(')')?;
    let mut fields = fields.split_ascii_whitespace();
    Some(Stat {
        name: head.split_once('(')?.1.to_string(),
        state: fields.next()?.chars().next()?,
        parent_pid: fields.next()?.parse().ok()?,
        started: fields.nth(17)?.parse().ok()?,
    })
}

pub fn process_image_path(pid: u32) -> io::Result<String> {
    Ok(std::fs::read_link(format!("/proc/{pid}/exe"))?
        .to_string_lossy()
        .into_owned())
}

pub fn process_created(pid: u32) -> Option<u64> {
    stat(pid).map(|stat| stat.started)
}

pub fn process_alive(pid: u32, created: Option<u64>) -> bool {
    stat(pid).is_some_and(|stat| {
        !matches!(stat.state, 'Z' | 'X') && created.is_none_or(|created| stat.started == created)
    })
}

type ExitCallback = Box<dyn Fn() + Send + Sync>;

pub struct ProcessWatch {
    stop: Option<PipeWriter>,
    thread: Option<JoinHandle<()>>,
}

impl ProcessWatch {
    pub fn start(pid: u32, on_exit: ExitCallback) -> io::Result<Option<ProcessWatch>> {
        let descriptor = unsafe { libc::syscall(libc::SYS_pidfd_open, pid as libc::pid_t, 0) };
        if descriptor < 0 {
            let error = io::Error::last_os_error();
            return if error.raw_os_error() == Some(libc::ESRCH) {
                Ok(None)
            } else {
                Err(error)
            };
        }
        let process = unsafe { OwnedFd::from_raw_fd(descriptor as i32) };
        let (stopped, stop) = io::pipe()?;
        let thread = std::thread::Builder::new()
            .name("beacon-watch".to_string())
            .spawn(move || {
                let mut watched =
                    [process.as_raw_fd(), stopped.as_raw_fd()].map(|fd| libc::pollfd {
                        fd,
                        events: libc::POLLIN,
                        revents: 0,
                    });
                while unsafe { libc::poll(watched.as_mut_ptr(), 2, -1) } < 0 {
                    if io::Error::last_os_error().kind() != io::ErrorKind::Interrupted {
                        return;
                    }
                }
                if watched[1].revents == 0 {
                    on_exit();
                }
            })?;
        Ok(Some(ProcessWatch {
            stop: Some(stop),
            thread: Some(thread),
        }))
    }
}

impl Drop for ProcessWatch {
    fn drop(&mut self) {
        self.stop.take();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

pub fn hide_console_window(_command: &mut tokio::process::Command) {}

pub fn process_parents() -> io::Result<Vec<Process>> {
    Ok(std::fs::read_dir("/proc")?
        .flatten()
        .filter_map(|entry| {
            let pid = entry.file_name().to_str()?.parse().ok()?;
            let stat = stat(pid)?;
            Some(Process {
                pid,
                parent_pid: stat.parent_pid,
                image_name: stat.name,
                image_path: String::new(),
            })
        })
        .collect())
}

pub fn top_level_windows() -> Vec<Window> {
    Vec::new()
}

pub fn foreground_window() -> isize {
    0
}

pub fn window_process(_hwnd: isize) -> u32 {
    0
}

pub fn window_title(_hwnd: isize) -> String {
    String::new()
}

pub fn idle_for() -> Duration {
    Duration::ZERO
}

pub fn screen_locked() -> bool {
    false
}

pub fn bring_to_front(_hwnd: isize) -> bool {
    false
}

pub fn flash(_hwnd: isize) {}

pub fn open_link(link: &str) -> io::Result<()> {
    let mut opener = Command::new("xdg-open")
        .arg(link)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    std::thread::spawn(move || opener.wait());
    Ok(())
}

pub mod clipboard {
    use super::{Command, Stdio, Write, io};

    pub fn set_text(text: &str) -> io::Result<()> {
        for (program, arguments) in [
            ("wl-copy", &[] as &[&str]),
            ("xclip", &["-selection", "clipboard"]),
        ] {
            let started = Command::new(program)
                .args(arguments)
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn();
            let mut copier = match started {
                Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
                started => started?,
            };
            let written = copier
                .stdin
                .take()
                .ok_or_else(|| io::Error::other("the clipboard program has no stdin"))?
                .write_all(text.as_bytes());
            if copier.wait()?.success() && written.is_ok() {
                return Ok(());
            }
        }
        Err(io::Error::other(
            "cannot copy: neither wl-copy nor xclip could set the clipboard",
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    #[test]
    fn the_parent_snapshot_has_no_image_paths_and_one_is_read_on_demand() {
        let own_pid = std::process::id();
        let own = process_parents()
            .unwrap()
            .into_iter()
            .find(|process| process.pid == own_pid)
            .unwrap();
        assert!(own.image_path.is_empty());
        assert_eq!(own.parent_pid, std::os::unix::process::parent_id());
        let path = process_image_path(own_pid).unwrap();
        assert_eq!(Path::new(&path), std::env::current_exe().unwrap());
    }

    #[test]
    fn a_zombie_is_dead_and_its_watch_fires() {
        let mut child = Command::new("sleep").arg("60").spawn().unwrap();
        let pid = child.id();
        let created = process_created(pid);
        assert!(process_alive(pid, created));
        assert!(!process_alive(pid, created.map(|created| created + 1)));
        let (exited, on_exit) = mpsc::channel();
        let exited = std::sync::Mutex::new(exited);
        let _watch = ProcessWatch::start(
            pid,
            Box::new(move || exited.lock().unwrap().send(()).unwrap()),
        )
        .unwrap()
        .unwrap();
        assert!(on_exit.recv_timeout(Duration::from_millis(100)).is_err());
        child.kill().unwrap();
        on_exit.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(!process_alive(pid, created));
        child.wait().unwrap();
        assert!(ProcessWatch::start(pid, Box::new(|| {})).unwrap().is_none());
    }

    #[test]
    fn a_dropped_watch_never_fires() {
        let mut child = Command::new("sleep").arg("60").spawn().unwrap();
        let (exited, on_exit) = mpsc::channel();
        let exited = std::sync::Mutex::new(exited);
        let watch = ProcessWatch::start(
            child.id(),
            Box::new(move || exited.lock().unwrap().send(()).unwrap()),
        )
        .unwrap();
        drop(watch);
        child.kill().unwrap();
        child.wait().unwrap();
        assert!(on_exit.recv_timeout(Duration::from_millis(100)).is_err());
    }
}
