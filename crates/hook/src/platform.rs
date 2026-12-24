#[cfg(windows)]
mod terminal;
#[cfg(unix)]
mod unix;
#[cfg(windows)]
mod windows;

#[cfg(windows)]
pub use terminal::type_prompt;
#[cfg(unix)]
pub use unix::*;
#[cfg(windows)]
pub use windows::*;
