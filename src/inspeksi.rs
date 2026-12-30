//! DevTools theming stripped.
use std::path::Path;
pub fn prepare(_dir: &Path) {}
pub fn watch(_pid: u32) {}
pub fn colors(_dark: bool, _bg: u32, _fg: u32) {}
pub fn panels(_dark: bool, _c: [u32; 8]) {}
pub fn script() -> String { String::new() }
