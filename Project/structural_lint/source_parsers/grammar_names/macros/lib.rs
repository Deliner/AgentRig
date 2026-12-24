mod grammar_check;
#[cfg(test)]
mod tests;

use grammar_check::{Space, checked};
use proc_macro::TokenStream;

// DECISION: D279
#[proc_macro]
pub fn node(input: TokenStream) -> TokenStream {
    checked(input, Space::Node)
}

#[proc_macro]
pub fn field(input: TokenStream) -> TokenStream {
    checked(input, Space::Field)
}
