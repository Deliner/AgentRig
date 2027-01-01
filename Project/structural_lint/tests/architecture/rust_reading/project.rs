use crate::structural_lint::tests::architecture::dependency_rules::measured;
use crate::structural_lint::tests::architecture::rust_resolution::used_outside;
use crate::structural_lint::tests::architecture::{Consumer, Language};
use serde_json::Value;

const RULE: &str = "file-cycle";
const FOREIGN: &str = "#[macro_export] macro_rules! json { ($($text:tt)*) => { () } }
#[macro_export] macro_rules! none { ($($text:tt)*) => {} }
#[macro_export] macro_rules! same { ($($one:item)*) => { $($one)* } }
#[macro_export] macro_rules! pass { ($($text:tt)*) => { $($text)* } }
#[macro_export] macro_rules! fore { ($($text:tt)*) => { () } }
pub fn lone() {}
pub fn pair() {}
pub mod pair { pub fn go() {} }
#[macro_export] macro_rules! checked { ($($name:ty),*) => { $(const _: fn($name) = drop;)* } }
pub mod tools { pub fn go() {} }
pub mod format { pub fn go() {} }
pub mod owned { pub struct String; pub use super::json as vec; }
pub mod shown { pub trait Debug {} pub trait Hash { fn run(&self) {} fn given() {} } }
#[macro_export] macro_rules! cfg_if {
    (if #[cfg($on:meta)] { $($one:item)* } else { $($two:item)* }) => {
        $(#[cfg($on)] $one)* $(#[cfg(not($on))] $two)*
    }
}
";

pub(super) fn written(files: &[(&str, &str)]) -> Consumer {
    measured(Language::Rust, RULE, files)
}

pub(super) fn compiled(files: &[(&str, &str)]) -> Consumer {
    let consumer = written(files);
    let foreign = files.iter().any(|(_, text)| text.contains("fore::"));
    if foreign {
        consumer.write("fore.rs", FOREIGN);
        consumer.compiles("fore.rs", &[]);
        consumer.compiles("src/lib.rs", &["--extern", "fore"]);
        consumer.external("rust: [std, core, alloc, fore]");
    } else {
        consumer.compiles("src/lib.rs", &[]);
    }
    consumer
}

pub(super) fn used(files: &[(&str, &str)], directory: &str) -> Value {
    let consumer = compiled(files);
    consumer.passes();
    used_outside(&consumer, directory)
}

pub(super) fn library(source: &str) -> Consumer {
    compiled(&[("src/lib.rs", source)])
}
