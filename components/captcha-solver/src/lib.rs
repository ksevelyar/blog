mod font;
mod generator;

pub use generator::{Captcha, HEIGHT, SYMBOLS, WIDTH, generate};
pub mod captcha_model;

#[cfg(target_arch = "wasm32")]
mod browser;
