//! Turns the paths in a prompt and the standard input into context blocks.

use std::env;
use std::fs;

pub use super::files::Attachment;
use super::files::expand_path;
use super::text::{indent_block, looks_like_path, split_args};

/// Reads a path only when it is a regular file, ignoring directories and pipes.
fn read_regular_file(path: &str) -> Option<String> {
    match fs::metadata(path) {
        Ok(meta) if meta.is_file() => fs::read_to_string(path).ok(),
        _ => None,
    }
}

/// Extracts file attachments from tokenized input.
fn extract_attachments_from_tokens(
    tokens: &[String],
    read: impl Fn(&str) -> Option<String>,
    home: Option<&str>,
) -> (Vec<String>, Vec<Attachment>) {
    let mut remaining = Vec::new();
    let mut attachments = Vec::new();

    for token in tokens {
        if !looks_like_path(token) {
            remaining.push(token.clone());
            continue;
        }

        match read(&expand_path(token, home)) {
            Some(content) => attachments.push(Attachment {
                path: token.clone(),
                content,
            }),
            None => remaining.push(token.clone()),
        }
    }

    (remaining, attachments)
}

/// Extracts file attachments from a raw input string.
pub fn extract_attachments_from_input(input: &str) -> Vec<Attachment> {
    let home = env::var("HOME").ok();
    let tokens = split_args(input);
    let (_remaining, attachments) =
        extract_attachments_from_tokens(&tokens, read_regular_file, home.as_deref());
    attachments
}

/// Formats a request, standard input, and readable file attachments as user content.
pub fn format_user_content(request: &str, stdin: &str) -> String {
    let attachments = extract_attachments_from_input(request);
    let attached_files = format_attached_files(
        if stdin.trim().is_empty() {
            None
        } else {
            Some(stdin)
        },
        &attachments,
    );

    let mut content = request.trim().to_string();
    if let Some(block) = attached_files {
        if !content.is_empty() {
            content.push_str("\n\n");
        }
        content.push_str(&block);
    }

    content
}

/// Formats stdin and file attachments into a single attached files block.
pub fn format_attached_files(stdin: Option<&str>, attachments: &[Attachment]) -> Option<String> {
    let mut sections = Vec::new();
    if let Some(content) = stdin.filter(|content| !content.trim().is_empty()) {
        sections.push(format!(
            "-- FILE: STDIN --\n{}",
            indent_block(content, "      ")
        ));
    }
    for attachment in attachments {
        sections.push(format!(
            "-- FILE: {} --\n{}",
            attachment.path,
            indent_block(&attachment.content, "      ")
        ));
    }
    if sections.is_empty() {
        return None;
    }
    let mut out = String::new();
    out.push_str(":: ATTACHED FILES ::\n\n");
    out.push_str(&sections.join("\n\n"));
    out.push_str("\n\n:: END ATTACHED FILES ::");
    Some(out)
}

#[cfg(test)]
#[path = "./testing/attach/mod.rs"]
mod tests;
