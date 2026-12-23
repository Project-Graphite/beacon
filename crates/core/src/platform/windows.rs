use crate::focus::{Process, Window};
use std::ffi::c_void;
use std::fs::{File, OpenOptions};
use std::io;
use std::os::windows::io::AsRawHandle;
use std::path::Path;
use std::ptr::{null, null_mut};
use std::rc::Rc;
use std::time::{Duration, Instant};
use tokio::net::windows::named_pipe::{NamedPipeServer, ServerOptions};
use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS, ERROR_INSUFFICIENT_BUFFER,
    ERROR_PIPE_BUSY, FILETIME, GetLastError, HANDLE, HWND, INVALID_HANDLE_VALUE, LPARAM, LocalFree,
    MAX_PATH, WAIT_TIMEOUT,
};
use windows_sys::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows_sys::Win32::Security::Cryptography::{
    BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptGenRandom,
};
use windows_sys::Win32::Security::{
    GetTokenInformation, PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER,
    TokenUser,
};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::Pipes::{GetNamedPipeClientProcessId, WaitNamedPipeW};
use windows_sys::Win32::System::StationsAndDesktops::{
    CloseDesktop, DESKTOP_SWITCHDESKTOP, OpenInputDesktop,
};
use windows_sys::Win32::System::SystemInformation::GetTickCount;
use windows_sys::Win32::System::Threading::{
    CREATE_NO_WINDOW, CreateMutexW, GetCurrentProcess, GetProcessTimes, OpenProcess,
    OpenProcessToken, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
    QueryFullProcessImageNameW, RegisterWaitForSingleObject, UnregisterWaitEx, WT_EXECUTEONLYONCE,
    WaitForSingleObject,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, FLASHW_TIMERNOFG, FLASHW_TRAY, FLASHWINFO, FlashWindowEx, GetClassNameW,
    GetForegroundWindow, GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindowVisible,
    SW_RESTORE, SW_SHOWNORMAL, SetForegroundWindow, ShowWindow,
};
use windows_sys::core::BOOL;

const PIPE_PREFIX: &str = r"\\.\pipe\beacon-";
const LISTENERS: usize = 2;

pub type Pipe = File;
pub type PipeStream = NamedPipeServer;

pub struct PipeListener {
    security: Rc<PipeSecurity>,
    pipe_name: String,
    server: NamedPipeServer,
}

impl PipeListener {
    pub fn bind(_home: &Path, id: &str) -> io::Result<(String, Vec<PipeListener>)> {
        let pipe_name = format!("{PIPE_PREFIX}{id}");
        let security = Rc::new(PipeSecurity::current_user_only()?);
        let listeners = (0..LISTENERS)
            .map(|index| {
                Ok(PipeListener {
                    security: security.clone(),
                    pipe_name: pipe_name.clone(),
                    server: create_instance(&security, &pipe_name, index == 0)?,
                })
            })
            .collect::<io::Result<Vec<_>>>()?;
        Ok((pipe_name, listeners))
    }

    pub async fn accept(&mut self) -> io::Result<io::Result<PipeStream>> {
        let connected = self.server.connect().await;
        let next = create_instance(&self.security, &self.pipe_name, false)?;
        let client = std::mem::replace(&mut self.server, next);
        Ok(connected.map(|()| client))
    }
}

fn create_instance(
    security: &PipeSecurity,
    pipe_name: &str,
    first: bool,
) -> io::Result<NamedPipeServer> {
    let mut options = ServerOptions::new();
    options
        .first_pipe_instance(first)
        .reject_remote_clients(true);
    unsafe { options.create_with_security_attributes_raw(pipe_name, security.attributes()) }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn check(succeeded: i32) -> io::Result<()> {
    if succeeded == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

pub fn random_bytes<const N: usize>() -> io::Result<[u8; N]> {
    let mut bytes = [0u8; N];
    let status = unsafe {
        BCryptGenRandom(
            null_mut(),
            bytes.as_mut_ptr(),
            N as u32,
            BCRYPT_USE_SYSTEM_PREFERRED_RNG,
        )
    };
    if status != 0 {
        return Err(io::Error::other(format!(
            "BCryptGenRandom failed with status {status:#x}"
        )));
    }
    Ok(bytes)
}

pub struct InstanceLock(HANDLE);

unsafe impl Send for InstanceLock {}

impl InstanceLock {
    pub fn acquire(home: &Path) -> io::Result<InstanceLock> {
        let key = std::fs::canonicalize(home)?
            .to_string_lossy()
            .to_lowercase();
        let hash = key.bytes().fold(0xcbf2_9ce4_8422_2325u64, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3)
        });
        let name = wide(&format!(r"Local\beacon-core-{hash:016x}"));
        let handle = unsafe { CreateMutexW(null(), 0, name.as_ptr()) };
        if handle.is_null() {
            return Err(io::Error::last_os_error());
        }
        if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
            unsafe { CloseHandle(handle) };
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                format!("a Beacon core is already running for {}", home.display()),
            ));
        }
        Ok(InstanceLock(handle))
    }
}

impl Drop for InstanceLock {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0) };
    }
}

struct PipeSecurity {
    attributes: SECURITY_ATTRIBUTES,
}

impl PipeSecurity {
    fn current_user_only() -> io::Result<PipeSecurity> {
        let sddl = wide(&format!("D:P(A;;GA;;;{})", current_user_sid()?));
        let mut descriptor: PSECURITY_DESCRIPTOR = null_mut();
        check(unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                sddl.as_ptr(),
                SDDL_REVISION_1,
                &mut descriptor,
                null_mut(),
            )
        })?;
        Ok(PipeSecurity {
            attributes: SECURITY_ATTRIBUTES {
                nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
                lpSecurityDescriptor: descriptor,
                bInheritHandle: 0,
            },
        })
    }

    fn attributes(&self) -> *mut c_void {
        (&self.attributes as *const SECURITY_ATTRIBUTES)
            .cast_mut()
            .cast()
    }
}

impl Drop for PipeSecurity {
    fn drop(&mut self) {
        unsafe { LocalFree(self.attributes.lpSecurityDescriptor) };
    }
}

fn current_user_sid() -> io::Result<String> {
    let mut token: HANDLE = null_mut();
    check(unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) })?;
    let mut needed = 0u32;
    unsafe { GetTokenInformation(token, TokenUser, null_mut(), 0, &mut needed) };
    let mut buffer = vec![0u64; (needed as usize).div_ceil(8)];
    let filled = check(unsafe {
        GetTokenInformation(
            token,
            TokenUser,
            buffer.as_mut_ptr().cast(),
            needed,
            &mut needed,
        )
    });
    unsafe { CloseHandle(token) };
    filled?;
    let user = unsafe { &*(buffer.as_ptr() as *const TOKEN_USER) };
    let mut text = null_mut();
    check(unsafe { ConvertSidToStringSidW(user.User.Sid, &mut text) })?;
    let length = (0..)
        .take_while(|&index| unsafe { *text.add(index) } != 0)
        .count();
    let sid = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(text, length) });
    unsafe { LocalFree(text.cast()) };
    Ok(sid)
}

pub fn open_pipe(name: &str, timeout: Duration) -> io::Result<File> {
    let deadline = Instant::now() + timeout;
    let wide_name = wide(name);
    loop {
        match OpenOptions::new().read(true).write(true).open(name) {
            Err(error) if error.raw_os_error() == Some(ERROR_PIPE_BUSY as i32) => {
                let remaining_ms = deadline
                    .saturating_duration_since(Instant::now())
                    .as_millis() as u32;
                if remaining_ms == 0 {
                    return Err(error);
                }
                unsafe { WaitNamedPipeW(wide_name.as_ptr(), remaining_ms) };
            }
            opened => return opened,
        }
    }
}

pub fn process_image_path(pid: u32) -> io::Result<String> {
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if process.is_null() {
        return Err(io::Error::last_os_error());
    }
    let queried = match query_image_path(process, &mut [0u16; MAX_PATH as usize]) {
        Err(error) if error.raw_os_error() == Some(ERROR_INSUFFICIENT_BUFFER as i32) => {
            query_image_path(process, &mut vec![0u16; 32_768])
        }
        queried => queried,
    };
    unsafe { CloseHandle(process) };
    queried
}

fn query_image_path(process: HANDLE, buffer: &mut [u16]) -> io::Result<String> {
    let mut length = buffer.len() as u32;
    check(unsafe {
        QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            buffer.as_mut_ptr(),
            &mut length,
        )
    })?;
    Ok(String::from_utf16_lossy(&buffer[..length as usize]))
}

pub fn pipe_client_pid(pipe: &PipeStream) -> io::Result<u32> {
    let mut pid = 0;
    check(unsafe { GetNamedPipeClientProcessId(pipe.as_raw_handle(), &mut pid) })?;
    Ok(pid)
}

pub fn process_created(pid: u32) -> Option<u64> {
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if process.is_null() {
        return None;
    }
    let unset = FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    };
    let (mut created, mut exited, mut kernel, mut user) = (unset, unset, unset, unset);
    let queried =
        unsafe { GetProcessTimes(process, &mut created, &mut exited, &mut kernel, &mut user) } != 0;
    unsafe { CloseHandle(process) };
    queried.then(|| (u64::from(created.dwHighDateTime) << 32) | u64::from(created.dwLowDateTime))
}

pub fn process_alive(pid: u32, created: Option<u64>) -> bool {
    if created.is_some_and(|created| process_created(pid) != Some(created)) {
        return false;
    }
    let process = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, pid) };
    if process.is_null() {
        return unsafe { GetLastError() } == ERROR_ACCESS_DENIED;
    }
    let running = unsafe { WaitForSingleObject(process, 0) } == WAIT_TIMEOUT;
    unsafe { CloseHandle(process) };
    running
}

type ExitCallback = Box<dyn Fn() + Send + Sync>;

pub struct ProcessWatch {
    wait: HANDLE,
    process: HANDLE,
    callback: *mut ExitCallback,
}

impl ProcessWatch {
    pub fn start(pid: u32, on_exit: ExitCallback) -> io::Result<Option<ProcessWatch>> {
        let process = unsafe {
            OpenProcess(
                PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION,
                0,
                pid,
            )
        };
        if process.is_null() {
            let error = io::Error::last_os_error();
            return if error.raw_os_error() == Some(ERROR_ACCESS_DENIED as i32) {
                Err(error)
            } else {
                Ok(None)
            };
        }
        let callback = Box::into_raw(Box::new(on_exit));
        let mut wait: HANDLE = null_mut();
        let registered = check(unsafe {
            RegisterWaitForSingleObject(
                &mut wait,
                process,
                Some(process_exited),
                callback as *const c_void,
                u32::MAX,
                WT_EXECUTEONLYONCE,
            )
        });
        if let Err(error) = registered {
            unsafe {
                CloseHandle(process);
                drop(Box::from_raw(callback));
            }
            return Err(error);
        }
        Ok(Some(ProcessWatch {
            wait,
            process,
            callback,
        }))
    }
}

unsafe extern "system" fn process_exited(context: *mut c_void, _timed_out: bool) {
    let callback = unsafe { &*(context as *const ExitCallback) };
    callback();
}

impl Drop for ProcessWatch {
    fn drop(&mut self) {
        unsafe {
            UnregisterWaitEx(self.wait, INVALID_HANDLE_VALUE);
            CloseHandle(self.process);
            drop(Box::from_raw(self.callback));
        }
    }
}

pub fn hide_console_window(command: &mut tokio::process::Command) {
    command.creation_flags(CREATE_NO_WINDOW);
}

fn text_until_nul(units: &[u16]) -> String {
    let length = units
        .iter()
        .position(|&unit| unit == 0)
        .unwrap_or(units.len());
    String::from_utf16_lossy(&units[..length])
}

pub fn process_parents() -> io::Result<Vec<Process>> {
    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snapshot == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    let mut entry = PROCESSENTRY32W {
        dwSize: size_of::<PROCESSENTRY32W>() as u32,
        ..unsafe { std::mem::zeroed() }
    };
    let mut processes = Vec::new();
    let mut listed = unsafe { Process32FirstW(snapshot, &mut entry) } != 0;
    while listed {
        processes.push(Process {
            pid: entry.th32ProcessID,
            parent_pid: entry.th32ParentProcessID,
            image_name: text_until_nul(&entry.szExeFile),
            image_path: String::new(),
        });
        listed = unsafe { Process32NextW(snapshot, &mut entry) } != 0;
    }
    unsafe { CloseHandle(snapshot) };
    Ok(processes)
}

pub fn top_level_windows() -> Vec<Window> {
    let mut windows = Vec::new();
    unsafe {
        EnumWindows(
            Some(collect_window),
            &mut windows as *mut Vec<Window> as LPARAM,
        )
    };
    windows
}

unsafe extern "system" fn collect_window(hwnd: HWND, data: LPARAM) -> BOOL {
    if unsafe { IsWindowVisible(hwnd) } != 0 {
        let windows = unsafe { &mut *(data as *mut Vec<Window>) };
        let mut pid = 0;
        let mut title = [0u16; 512];
        let mut class = [0u16; 256];
        unsafe {
            GetWindowThreadProcessId(hwnd, &mut pid);
            GetWindowTextW(hwnd, title.as_mut_ptr(), title.len() as i32);
            GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32);
        }
        windows.push(Window {
            hwnd: hwnd as isize,
            pid,
            title: text_until_nul(&title),
            class: text_until_nul(&class),
        });
    }
    1
}

pub fn foreground_window() -> isize {
    unsafe { GetForegroundWindow() as isize }
}

pub fn window_process(hwnd: isize) -> u32 {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(hwnd as HWND, &mut pid) };
    pid
}

pub fn window_title(hwnd: isize) -> String {
    let mut title = [0u16; 512];
    unsafe { GetWindowTextW(hwnd as HWND, title.as_mut_ptr(), title.len() as i32) };
    text_until_nul(&title)
}

pub fn idle_for() -> Duration {
    let mut last = LASTINPUTINFO {
        cbSize: size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    if unsafe { GetLastInputInfo(&mut last) } == 0 {
        return Duration::ZERO;
    }
    Duration::from_millis(u64::from(
        unsafe { GetTickCount() }.wrapping_sub(last.dwTime),
    ))
}

pub fn screen_locked() -> bool {
    let desktop = unsafe { OpenInputDesktop(0, 0, DESKTOP_SWITCHDESKTOP) };
    if desktop.is_null() {
        return true;
    }
    unsafe { CloseDesktop(desktop) };
    false
}

pub fn bring_to_front(hwnd: isize) -> bool {
    let hwnd = hwnd as HWND;
    unsafe {
        if IsIconic(hwnd) != 0 {
            ShowWindow(hwnd, SW_RESTORE);
        }
        SetForegroundWindow(hwnd) != 0
    }
}

pub fn flash(hwnd: isize) {
    unsafe {
        FlashWindowEx(&FLASHWINFO {
            cbSize: size_of::<FLASHWINFO>() as u32,
            hwnd: hwnd as HWND,
            dwFlags: FLASHW_TRAY | FLASHW_TIMERNOFG,
            uCount: 0,
            dwTimeout: 0,
        })
    };
}

pub fn open_link(link: &str) -> io::Result<()> {
    let result = unsafe {
        ShellExecuteW(
            null_mut(),
            wide("open").as_ptr(),
            wide(link).as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        )
    } as isize;
    if result <= 32 {
        return Err(io::Error::other(format!(
            "ShellExecuteW failed with {result}"
        )));
    }
    Ok(())
}

pub mod clipboard {
    use super::{check, wide};
    use std::io;
    use std::ptr::null_mut;
    use windows_sys::Win32::Foundation::GlobalFree;
    use windows_sys::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
    };
    use windows_sys::Win32::System::Memory::{
        GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock,
    };
    use windows_sys::Win32::System::Ole::CF_UNICODETEXT;

    pub fn set_text(text: &str) -> io::Result<()> {
        let units = wide(text);
        check(unsafe { OpenClipboard(null_mut()) })?;
        let stored = store(&units);
        unsafe { CloseClipboard() };
        stored
    }

    fn store(units: &[u16]) -> io::Result<()> {
        check(unsafe { EmptyClipboard() })?;
        let memory = unsafe { GlobalAlloc(GMEM_MOVEABLE, size_of_val(units)) };
        if memory.is_null() {
            return Err(io::Error::last_os_error());
        }
        let target = unsafe { GlobalLock(memory) }.cast::<u16>();
        if target.is_null() {
            let error = io::Error::last_os_error();
            unsafe { GlobalFree(memory) };
            return Err(error);
        }
        unsafe {
            std::ptr::copy_nonoverlapping(units.as_ptr(), target, units.len());
            GlobalUnlock(memory);
        }
        if unsafe { SetClipboardData(u32::from(CF_UNICODETEXT), memory) }.is_null() {
            let error = io::Error::last_os_error();
            unsafe { GlobalFree(memory) };
            return Err(error);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_parent_snapshot_has_no_image_paths_and_one_is_read_on_demand() {
        let own_pid = std::process::id();
        let own = process_parents()
            .unwrap()
            .into_iter()
            .find(|process| process.pid == own_pid)
            .unwrap();
        assert!(own.image_path.is_empty());
        let path = process_image_path(own_pid).unwrap();
        assert!(
            path.to_lowercase()
                .ends_with(&own.image_name.to_lowercase())
        );
    }
}
