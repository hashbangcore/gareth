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
    let prompt = build_prompt(request, &stdin, system_instruction);

    if args.dump {
        terminal::print_prompt(&prompt);
        return Ok(());
    }

    let response = service.complete(&prompt).await?;

    if args.verbose {
        terminal::print_labeled("USER", &prompt);
        terminal::print_labeled("LLM", response.trim());
    } else {
        println!("{}", terminal::render_markdown(&response));
    }

    Ok(())
}

/// Builds the prompt that is sent to the model.
fn build_prompt(request: &str, stdin: &str, system_instruction: Option<&str>) -> String {
    let attachments = attach::extract_attachments_from_input(request);
    let attached_files = attach::format_attached_files(
        if stdin.trim().is_empty() {
            None
        } else {
            Some(stdin)
        },
        &attachments,
    );

    let mut prompt = String::new();
    if let Some(instruction) = system_instruction {
        prompt.push_str(&crate::operations::skills::instruction_block(instruction));
        prompt.push_str("\n\n");
    }
    prompt.push_str(":: USER HINT ::\n");
    prompt.push_str(request.trim());
    prompt.push_str("\n:: END USER HINT ::");
    if let Some(block) = attached_files {
        prompt.push_str("\n\n");
        prompt.push_str(&block);
    }

    prompt
}

#[cfg(test)]
mod tests {
    use super::build_prompt;

    #[test]
    fn wraps_the_request_in_the_user_hint_block() {
        let prompt = build_prompt("a question", "", None);
        assert!(prompt.contains(":: USER HINT ::\na question\n:: END USER HINT ::"));
        assert!(!prompt.contains("ATTACHED FILES"));
    }

    #[test]
    fn attaches_the_stdin() {
        let prompt = build_prompt("a question", "content\n", None);
        assert!(prompt.contains(":: ATTACHED FILES ::"));
        assert!(prompt.contains("content"));
    }

    #[test]
    fn adds_a_skill_before_the_user_prompt() {
        let prompt = build_prompt("a question", "", Some("Keep docs concise."));

        assert!(prompt.starts_with(
            ":: SYSTEM INSTRUCTION ::\nKeep docs concise.\n:: END SYSTEM INSTRUCTION ::\n\n"
        ));
        assert!(prompt.contains(":: USER HINT ::\na question\n:: END USER HINT ::"));
    }
}
