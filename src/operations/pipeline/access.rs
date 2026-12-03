//! Builds the prompt and asks the model for an answer.

use crate::core;
use crate::util::{attach, terminal};

pub async fn dispatch(
    service: &core::Service,
    args: &crate::cli::Cli,
    request: &str,
    stdin: String,
    system_instruction: Option<&str>,
) -> Result<(), Box<dyn std::error::Error>> {
    let messages = build_messages(request, &stdin, system_instruction);

    if args.dump {
        terminal::print_prompt(&core::describe(&messages, &[]));
        return Ok(());
    }

    let response = service.complete(&messages).await?;

    if args.verbose {
        terminal::print_labeled("USER", &messages.last().unwrap().content);
        terminal::print_labeled("LLM", response.trim());
    } else {
        println!("{}", terminal::render_markdown(&response));
    }

    Ok(())
}

/// Builds the prompt that is sent to the model.
fn build_messages(
    request: &str,
    stdin: &str,
    system_instruction: Option<&str>,
) -> Vec<core::Message> {
    let mut messages = Vec::new();
    if let Some(instruction) = system_instruction {
        messages.push(core::Message::system(instruction.trim()));
    }
    let prompt = attach::format_user_content(request, stdin);
    messages.push(core::Message::user(&prompt));
    messages
}

#[cfg(test)]
#[path = "./testing/access/mod.rs"]
mod tests;
