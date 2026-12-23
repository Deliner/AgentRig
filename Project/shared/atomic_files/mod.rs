mod atomic_json;
mod fingerprint;
mod overlay;
mod replaced_file;
mod replacement;
#[cfg(test)]
mod tests;

pub use atomic_json::{load_json, save_json, save_json_creating_parent};
pub use fingerprint::{digest, hex};
pub use overlay::Overlay;
pub use replacement::replace;
