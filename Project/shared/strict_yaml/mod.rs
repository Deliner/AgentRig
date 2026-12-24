// DECISION: D026
mod decoding;
#[cfg(test)]
mod tests;

pub use decoding::{decode, encode, read};
