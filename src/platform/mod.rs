//! The tray itself and everything that only one OS has (installer, autostart, single instance).

#[cfg(not(windows))]
mod unix;
#[cfg(windows)]
mod windows;

#[cfg(not(windows))]
pub use unix::run;
#[cfg(windows)]
pub use windows::run;
