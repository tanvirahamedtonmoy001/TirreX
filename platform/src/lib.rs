//! Everything the shell asks of Windows, one module per feature.
//!
//! Slow or blocking calls run on worker threads and report back through a `Post` closure.
//! Nothing here knows about the interface.
/// Do with less: there is only the battery, or the user wants it so.
pub static ECO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// The screen is off, or somebody has locked it.
pub static ASLEEP: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub mod agents;
pub mod apps;
pub mod audio;
pub mod clipboard;
pub mod explorer;
pub mod files;
pub mod image;
pub mod jumps;
pub mod keys;
pub mod media;
pub mod net;
pub mod notify;
pub mod ocr;
pub mod power;
pub mod privacy;
pub mod screen;
pub mod sqlite;
pub mod stats;
pub mod taskbar;
pub mod tray;
pub mod util;
pub mod wallpaper;
pub mod web;
pub mod wins;

use std::sync::Arc;

/// How a worker thread reports back.
pub type Post<T> = Arc<dyn Fn(T) + Send + Sync>;

pub use windows::core::{Error, Result};
