use crate::{
    cli::Mode,
    permission::{decision, Action, Decision},
    provider::{ChatMessage, ChatRequest, ModelProvider},
    tools::Workspace,
};
use anyhow::{Context, Result};
use serde::Deserialize;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StepStatus {
    Running,
    Done,
    Blocked,
}

impl std::fmt::Display for StepStatus {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            StepStatus::Running => "running",
            StepStatus::Done => "done",
            StepStatus::Blocked => "blocked",
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskStep {
    pub status: StepStatus,
    pub summary: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentOutcome {
    pub steps: Vec<TaskStep>,
    pub final_text: String,
}

#[derive(Debug, Deserialize)]
struct ToolCall {
    tool: String,
    #[serde(default)]
    path: String,
    #[serde(default)]
    pattern: String,
    #[serde(default)]
    command: String,
}

pub async fn run<P>(
    provider: &P,
    cwd: &std::path::Path,
    mode: Mode,
    model: &str,
    prompt: &str,
) -> Result<AgentOutcome>
where
    P: ModelProvider,
{
    let workspace = Workspace::open(cwd).context("could not open the authorized workspace")?;
    let mut steps = vec![TaskStep {
        status: StepStatus::Running,
        summary: "Understand the request and choose read-only context".into(),
    }];
    let mut messages = vec![
        ChatMessage {
            role: "system".into(),
            content: system_prompt(mode, cwd),
        },
        ChatMessage {
            role: "user".into(),
            content: prompt.into(),
        },
    ];

    for iteration in 0..4 {
        let response = provider
            .chat(ChatRequest {
                model: model.to_string(),
                messages: messages.clone(),
            })
            .await
            .context("agent provider request failed")?;

        if let Some(call) = parse_tool_call(&response.content) {
            let result = execute_tool_call(&workspace, mode, &call);
            if result.is_ok() {
                steps.push(TaskStep {
                    status: StepStatus::Done,
                    summary: format!("{} completed", call.tool),
                });
            } else if let Err(error) = &result {
                steps.push(TaskStep {
                    status: StepStatus::Blocked,
                    summary: format!("{} blocked: {error}", call.tool),
                });
            }
            let tool_result = match result {
                Ok(value) => value,
                Err(error) => format!("blocked: {error}"),
            };
            messages.push(ChatMessage {
                role: "assistant".into(),
                content: response.content,
            });
            messages.push(ChatMessage {
                role: "user".into(),
                content: format!(
                    "Tool result:\n{tool_result}\nContinue or return a plain final answer."
                ),
            });
            if iteration == 3 {
                steps.push(TaskStep {
                    status: StepStatus::Blocked,
                    summary: "Tool loop reached a 4-step safety limit".into(),
                });
                return Ok(AgentOutcome {
                    final_text: "Stopped before additional tool calls. Review the result or retry with a narrower task.".into(),
                    steps,
                });
            }
        } else {
            if let Some(step) = steps.first_mut() {
                step.status = StepStatus::Done;
            }
            steps.push(TaskStep {
                status: StepStatus::Done,
                summary: "Prepare final response".into(),
            });
            return Ok(AgentOutcome {
                final_text: response.content,
                steps,
            });
        }
    }

    Ok(AgentOutcome {
        steps,
        final_text: "Agent loop stopped safely.".into(),
    })
}

fn system_prompt(mode: Mode, cwd: &std::path::Path) -> String {
    let context = crate::context::discover(cwd);
    let languages = context
        .languages
        .iter()
        .map(|(language, count)| format!("{language}={count}"))
        .collect::<Vec<_>>()
        .join(", ");
    let important = context.important_files.join(", ");
    let relevant = crate::context::relevant_files(cwd, 5)
        .iter()
        .filter_map(|path| path.strip_prefix(cwd).ok())
        .map(|path| path.display().to_string())
        .collect::<Vec<_>>()
        .join(", ");
    let memory = crate::memory::read(cwd)
        .ok()
        .flatten()
        .map(|memory| format!("\nProject memory:\n{}", memory.content))
        .unwrap_or_default();
    format!(
        "You are Nirmaan, a coding agent. Current mode: {mode:?}. Use only these tool calls as JSON with no extra text:\n\
         {{\"tool\":\"read_file\",\"path\":\"relative/path\"}}\n\
         {{\"tool\":\"search\",\"pattern\":\"text\"}}\n\
         {{\"tool\":\"run_command\",\"command\":\"safe command\"}}\n\
         Otherwise answer as plain text. Plan mode is read-only; Interactive requires approval for commands; Autonomous may run only routine commands.\n\
         Project context: {} files; languages: {}; important files: {}; relevant files: {}{memory}",
        context.file_count,
        languages,
        important,
        relevant
    )
}

fn parse_tool_call(text: &str) -> Option<ToolCall> {
    serde_json::from_str::<ToolCall>(text)
        .ok()
        .filter(|call| matches!(call.tool.as_str(), "read_file" | "search" | "run_command"))
}

fn execute_tool_call(workspace: &Workspace, mode: Mode, call: &ToolCall) -> Result<String> {
    match call.tool.as_str() {
        "read_file" => {
            if decision(mode, Action::Read) != Decision::Allow {
                anyhow::bail!("read action is denied in this mode");
            }
            workspace
                .read_file(std::path::Path::new(&call.path))
                .map(|text| format!("File contents:\n{text}"))
        }
        "search" => {
            if decision(mode, Action::Search) != Decision::Allow {
                anyhow::bail!("search action is denied in this mode");
            }
            let matches = workspace.search(&call.pattern)?;
            Ok(format!(
                "Matches:\n{}",
                matches
                    .iter()
                    .map(|path| path.display().to_string())
                    .collect::<Vec<_>>()
                    .join("\n")
            ))
        }
        "run_command" => {
            if decision(mode, Action::RunCommand) != Decision::Allow
                && decision(mode, Action::RunCommand) != Decision::Ask
            {
                anyhow::bail!("command execution is denied in this mode");
            }
            if mode == Mode::Plan {
                anyhow::bail!("command execution is denied in Plan mode");
            }
            if mode == Mode::Interactive {
                anyhow::bail!("command execution requires explicit approval in Interactive mode");
            }
            let output = crate::tools::run_command(&call.command, workspace.root())?;
            Ok(format!(
                "Exit: {:?}\nstdout:\n{}\nstderr:\n{}",
                output.exit_code, output.stdout, output.stderr
            ))
        }
        _ => anyhow::bail!("unknown tool"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::provider::{ChatRequest, ChatResponse};
    use anyhow::Result;
    use tempfile::tempdir;

    struct MockProvider {
        response: ChatResponse,
    }

    impl ModelProvider for MockProvider {
        async fn chat(&self, _request: ChatRequest) -> Result<ChatResponse> {
            Ok(self.response.clone())
        }
    }

    #[tokio::test]
    async fn run_returns_plain_final_answer_without_tools() {
        let root = tempdir().unwrap();
        let provider = MockProvider {
            response: ChatResponse {
                content: "The project is ready to inspect.".into(),
            },
        };
        let outcome = run(
            &provider,
            root.path(),
            Mode::Plan,
            "mock-model",
            "Explain the project",
        )
        .await
        .unwrap();
        assert_eq!(outcome.final_text, "The project is ready to inspect.");
        assert!(!outcome.steps.is_empty());
    }

    #[test]
    fn parses_supported_tool_calls() {
        assert_eq!(
            parse_tool_call(r#"{"tool":"read_file","path":"README.md"}"#)
                .unwrap()
                .tool,
            "read_file"
        );
        assert!(parse_tool_call(r#"{"tool":"delete_file","path":"README.md"}"#).is_none());
    }

    #[test]
    fn plan_mode_blocks_command_execution() {
        let root = tempdir().unwrap();
        let workspace = Workspace::open(root.path()).unwrap();
        let call = ToolCall {
            tool: "run_command".into(),
            path: String::new(),
            pattern: String::new(),
            command: "cargo test".into(),
        };
        assert!(execute_tool_call(&workspace, Mode::Plan, &call).is_err());
    }

    #[test]
    fn interactive_mode_requires_command_approval() {
        let root = tempdir().unwrap();
        let workspace = Workspace::open(root.path()).unwrap();
        let call = ToolCall {
            tool: "run_command".into(),
            path: String::new(),
            pattern: String::new(),
            command: "cargo test".into(),
        };
        assert!(execute_tool_call(&workspace, Mode::Interactive, &call).is_err());
    }
}
