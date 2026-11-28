use crate::config::Config;
use serde_json::Value;
use std::process::Stdio;
use tokio::{
    io::{AsyncBufReadExt, BufReader},
    process::Command,
    sync::mpsc,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AskKind {
    Task { actor_id: usize, task: String },
    AutoStart { from: usize, to: usize },
    AutoReply { from: usize, to: usize },
}

impl AskKind {
    pub fn is_task(&self) -> bool {
        matches!(self, Self::Task { .. })
    }
}

#[derive(Clone, Debug)]
pub struct AskRequest {
    pub kind: AskKind,
    pub actor_id: usize,
    pub name: &'static str,
    pub role: &'static str,
    pub agent: String,
    pub session_id: Option<String>,
    pub message: String,
    pub title: String,
    pub context: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct Reply {
    pub text: String,
    pub session_id: Option<String>,
}

#[derive(Clone, Debug)]
pub enum AgentEvent {
    Reply {
        actor_id: usize,
        kind: AskKind,
        reply: Reply,
    },
    Error {
        actor_id: usize,
        kind: AskKind,
        error: String,
    },
}

pub fn spawn_ask(tx: mpsc::UnboundedSender<AgentEvent>, cfg: Config, req: AskRequest) {
    tokio::spawn(async move {
        match ask(&cfg, &req).await {
            Ok(reply) => {
                let _ = tx.send(AgentEvent::Reply {
                    actor_id: req.actor_id,
                    kind: req.kind,
                    reply,
                });
            }
            Err(error) => {
                let _ = tx.send(AgentEvent::Error {
                    actor_id: req.actor_id,
                    kind: req.kind,
                    error,
                });
            }
        }
    });
}

async fn ask(cfg: &Config, req: &AskRequest) -> Result<Reply, String> {
    let mut cmd = Command::new(&cfg.opencode_bin);
    cmd.arg("run").arg("--format").arg("json");

    if let Some(model) = &cfg.model {
        cmd.arg("-m").arg(model);
    }
    let is_task = req.kind.is_task();
    if is_task {
        cmd.arg("--auto");
    } else {
        cmd.arg("--agent")
            .arg(cfg.agent.as_deref().unwrap_or(&req.agent));
    }

    cmd.arg("--dir").arg(&cfg.workdir);
    if !is_task && let Some(session) = &req.session_id {
        cmd.arg("--session").arg(session);
    } else {
        cmd.arg("--title").arg(&req.title);
    }
    cmd.arg(build_prompt(cfg, req));
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("cannot start {}: {e}", cfg.opencode_bin))?;
    let stdout = child.stdout.take().expect("stdout is piped");
    let stderr = child.stderr.take().expect("stderr is piped");
    let stderr_task = tokio::spawn(async move {
        let mut lines = BufReader::new(stderr).lines();
        let mut captured = String::new();
        while let Ok(Some(line)) = lines.next_line().await {
            captured.push_str(line.trim());
            captured.push('\n');
        }
        captured
    });

    let mut output = String::new();
    let mut session_id = None;
    let mut stream_error = None;
    let mut lines = BufReader::new(stdout).lines();

    while let Some(line) = lines.next_line().await.map_err(|e| e.to_string())? {
        if line.trim().is_empty() {
            continue;
        }
        let Ok(value) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        if let Some(id) = value.get("sessionID").and_then(Value::as_str) {
            session_id = Some(id.to_string());
        }
        match value.get("type").and_then(Value::as_str) {
            Some("text") => {
                if let Some(text) = value
                    .get("part")
                    .and_then(|p| p.get("text"))
                    .and_then(Value::as_str)
                {
                    output.push_str(text);
                    output.push('\n');
                }
            }
            Some("error") => {
                stream_error = Some(
                    value
                        .get("part")
                        .and_then(|p| p.get("error").or_else(|| p.get("message")))
                        .and_then(Value::as_str)
                        .unwrap_or("opencode reported an error")
                        .to_string(),
                );
                break;
            }
            _ => {}
        }
    }

    let status = child.wait().await.map_err(|e| e.to_string())?;
    let stderr_output = stderr_task.await.unwrap_or_default();

    if let Some(error) = stream_error {
        return Err(one_line(&error));
    }
    if !status.success() {
        let message = if stderr_output.trim().is_empty() {
            "opencode exited with an error"
        } else {
            &stderr_output
        };
        return Err(one_line(message));
    }

    let text = clean_reply(&output);
    if text.is_empty() {
        return Err("opencode returned an empty reply".to_string());
    }

    Ok(Reply { text, session_id })
}

fn build_prompt(cfg: &Config, req: &AskRequest) -> String {
    if let AskKind::Task { task, .. } = &req.kind {
        return format!(
            "You are {name}, the {role} in a very small AI office. The owner has given you real work to do.\n\
             Project folder: {workdir}\n\
             Task: {task}\n\n\
             Complete the task in that folder using your tools: create, edit, or delete files and run commands \
             as needed. Actually make the changes; do not just describe them. Do not write outside the project folder.\n\
             When you are done, reply out loud as {name} with one or two short plain-text sentences (at most 160 \
             characters) saying what you did and which files changed. No markdown, no quotes, no stage directions.",
            name = req.name,
            role = req.role,
            workdir = cfg.workdir.display(),
            task = task,
        );
    }

    let context = if req.context.is_empty() {
        "none".to_string()
    } else {
        req.context
            .iter()
            .map(|line| format!("- {line}"))
            .collect::<Vec<_>>()
            .join("\n")
    };

    format!(
        "You are {name}, the {role} in a very small AI office. Stay in character.\n\
         Recent office chatter:\n{context}\n\n\
         Your next line: {message}\n\n\
         Reply out loud as {name}. Output only the spoken words. One or two short sentences, \
         plain text, at most 160 characters. No markdown, no quotes, no analysis, no preambles, \
         no stage directions, no tool calls.",
        name = req.name,
        role = req.role,
        context = context,
        message = req.message,
    )
}

fn clean_reply(raw: &str) -> String {
    let mut text = raw.replace("\r\n", "\n");
    if let Some(start) = text.find("<think>") {
        if let Some(offset) = text[start..].find("</think>") {
            text.replace_range(start..start + offset + "</think>".len(), " ");
        } else {
            text.truncate(start);
        }
    }

    let mut chosen = text
        .lines()
        .rev()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or("")
        .to_string();

    loop {
        let stripped =
            chosen.trim_matches(|c: char| matches!(c, '"' | '\'' | '`' | '*' | '#' | '>' | ' '));
        if stripped == chosen {
            break;
        }
        chosen = stripped.to_string();
    }

    if chosen.chars().count() > 220 {
        let truncated: String = chosen.chars().take(217).collect();
        chosen = format!("{truncated}...");
    }
    chosen
}

fn one_line(raw: &str) -> String {
    let line = raw
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or("opencode failed");
    line.chars().take(240).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_only_the_spoken_last_line() {
        let raw = "\"\"\"We need answer to user.\nNeed output exactly.\n\"\"\"ADA-OK\n";
        assert_eq!(clean_reply(raw), "ADA-OK");
    }

    #[test]
    fn strips_thinking_blocks() {
        assert_eq!(clean_reply("<think>plan</think>\nShip it.\n"), "Ship it.");
    }

    #[test]
    fn task_prompt_names_the_project_folder_and_asks_for_real_changes() {
        let cfg = Config {
            workdir: std::path::PathBuf::from("/tmp/example-project"),
            ..Config::default()
        };
        let req = AskRequest {
            kind: AskKind::Task {
                actor_id: 1,
                task: "add license.md".to_string(),
            },
            actor_id: 1,
            name: "Byte",
            role: "Programmer",
            agent: "office-programmer".to_string(),
            session_id: None,
            message: "add license.md".to_string(),
            title: "office-task:Byte".to_string(),
            context: Vec::new(),
        };
        let prompt = build_prompt(&cfg, &req);
        assert!(prompt.contains("/tmp/example-project"));
        assert!(prompt.contains("add license.md"));
        assert!(prompt.contains("create, edit, or delete files"));
        assert!(req.kind.is_task(), "task kind must enable tool use");
    }

    #[test]
    fn chat_prompt_stays_in_character_without_tools() {
        let cfg = Config::default();
        let req = AskRequest {
            kind: AskKind::AutoStart { from: 16, to: 0 },
            actor_id: 0,
            name: "Ada",
            role: "Researcher",
            agent: "office-researcher".to_string(),
            session_id: None,
            message: "hello".to_string(),
            title: "office-chat:Ada".to_string(),
            context: Vec::new(),
        };
        let prompt = build_prompt(&cfg, &req);
        assert!(prompt.contains("no tool calls"));
        assert!(!req.kind.is_task());
    }
}
