//! Reading the standard input.

use std::io::{self, IsTerminal, Read};

/// Reads all content from a reader, failing on invalid UTF-8.
fn read_stdin(mut reader: impl Read) -> io::Result<String> {
    let mut input = String::new();
    reader.read_to_string(&mut input)?;
    Ok(input)
}

/// Reads all stdin content when input is piped, otherwise returns empty string.
///
/// # Errors
///
/// Returns an error when the standard input cannot be read or is not valid
/// UTF-8.
pub fn get_stdin() -> io::Result<String> {
    let stdin = io::stdin();
    if stdin.is_terminal() {
        return Ok(String::new());
    }
    read_stdin(stdin)
}

#[cfg(test)]
#[path = "./testing/io/mod.rs"]
mod tests;
