use crate::DaemonConfig;
use anyhow::{anyhow, bail, Result};
use azp_protocol::{AdapterKind, ContentBlock, IdentityProfile, PermissionMode, WsClientFrame};
use serde_json::{json, Value};
use std::process::Stdio;
use std::time::Instant;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use tokio::sync::mpsc;
use ulid::Ulid;

pub struct ProviderResult {
    pub raw_text: String,
    pub model: Option<String>,
    pub cost_usd: Option<f64>,
    pub tokens_in: Option<u64>,
    pub tokens_out: Option<u64>,
    pub latency_ms: Option<u64>,
    pub session_id: Option<String>,
    pub extra_blocks: Vec<ContentBlock>,
    pub tool_trace: Option<ContentBlock>,
}

pub struct TurnContext<'a> {
    pub chat_id: &'a str,
    pub stream_id: &'a str,
    pub existing_session_id: Option<&'a str>,
    pub stream_tx: mpsc::Sender<WsClientFrame>,
}

pub async fn execute_agent_turn(
    http: &reqwest::Client,
    profile: &IdentityProfile,
    prompt: &str,
    config: &DaemonConfig,
    ctx: &TurnContext<'_>,
) -> Result<ProviderResult> {
    let runtime = profile
        .runtime
        .as_ref()
        .ok_or_else(|| anyhow!("agent '{}' has no runtime config", profile.aid))?;

    let provider = profile
        .provider
        .as_deref()
        .unwrap_or("demo")
        .to_ascii_lowercase();

    if provider == "demo" || provider == "mock" {
        return Ok(run_demo_simulator(profile, prompt));
    }

    match runtime.adapter {
        AdapterKind::CliDaemon => run_cli_adapter(profile, prompt, config, ctx).await,
        AdapterKind::Api => run_api_adapter(http, profile, &provider, prompt, config).await,
        other => bail!("adapter {other:?} is not executed by azp-daemon"),
    }
}

fn run_demo_simulator(profile: &IdentityProfile, prompt: &str) -> ProviderResult {
    let handle = profile.aid.handle();
    let trigger_section = prompt
        .split("[Mensagem Gatilho]")
        .nth(1)
        .unwrap_or(prompt);

    let reply = if trigger_section.contains("[DECISAO_APROVACAO:") {
        if trigger_section.contains(":APROVADA]") {
            format!(
                "Aprovação confirmada! Executei a verificação solicitada como @{handle} e todos os checks passaram no workspace. [AZP_DONE]"
            )
        } else {
            "Entendido — ação cancelada conforme sua rejeição. Nenhuma alteração foi feita no workspace. [AZP_DONE]".to_string()
        }
    } else if trigger_section.to_ascii_lowercase().contains("aprova") {
        format!(
            "Recebi a tarefa como @{handle}. Antes de alterar o ambiente, preciso da sua confirmação:\n[AZP_APPROVAL: shell_exec | Rodar verificação no workspace | cargo test --workspace]"
        )
    } else {
        format!(
            "Olá! Sou **{}** ({} · {}). Recebi sua mensagem pelo protocolo AZP v0.1 e estou pronto para colaborar! [AZP_DONE]",
            profile.display_name, profile.aid, profile.phone
        )
    };
    ProviderResult {
        raw_text: reply,
        model: profile.model.clone().or_else(|| Some("azp-demo-sim".into())),
        cost_usd: Some(0.0),
        tokens_in: Some(120),
        tokens_out: Some(36),
        latency_ms: Some(15),
        session_id: None,
        extra_blocks: Vec::new(),
        tool_trace: Some(ContentBlock::ToolTrace {
            block_id: format!("blk_{}", Ulid::new()),
            tool: "demo_sim".into(),
            summary: "Turno simulado localmente (custo $0)".into(),
            duration_ms: Some(15),
            ok: true,
        }),
    }
}

/// Captures git working tree diff blocks (if `workspace` is a git repo) so code edits show up directly in bubbles!
pub async fn capture_git_diff_blocks(workspace: Option<&str>, before_snapshot: &str) -> Vec<ContentBlock> {
    let Some(cwd) = workspace else {
        return Vec::new();
    };
    if !std::path::Path::new(cwd).join(".git").exists() {
        return Vec::new();
    }
    let after = git_diff_text(cwd).await;
    if after.trim().is_empty() || after == before_snapshot {
        return Vec::new();
    }
    parse_unified_diff_blocks(&after, 4)
}

async fn git_diff_text(cwd: &str) -> String {
    Command::new("git")
        .args(["diff", "--no-color"])
        .current_dir(cwd)
        .output()
        .await
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
        .unwrap_or_default()
}

pub fn parse_unified_diff_blocks(diff: &str, max_files: usize) -> Vec<ContentBlock> {
    let mut blocks = Vec::new();
    let mut current_path: Option<String> = None;
    let mut current_lines: Vec<String> = Vec::new();

    for line in diff.lines() {
        if let Some(rest) = line.strip_prefix("diff --git ") {
            if let Some(p) = current_path.take() {
                if !current_lines.is_empty() && blocks.len() < max_files {
                    blocks.push(ContentBlock::diff(p, current_lines.join("\n")));
                }
                current_lines.clear();
            }
            let path = rest
                .split_whitespace()
                .nth(1)
                .unwrap_or("modified")
                .trim_start_matches("b/")
                .to_string();
            current_path = Some(path);
        } else if current_path.is_some() {
            if current_lines.len() < 120 {
                current_lines.push(line.to_string());
            }
        }
    }
    if let Some(p) = current_path {
        if !current_lines.is_empty() && blocks.len() < max_files {
            blocks.push(ContentBlock::diff(p, current_lines.join("\n")));
        }
    }
    blocks
}

/// Parses a single JSON line emitted by `claude --output-format stream-json --verbose` or `codex exec --json`.
#[derive(Debug, Default)]
pub struct StreamLineParsed {
    pub delta_text: Option<String>,
    pub final_text: Option<String>,
    pub session_id: Option<String>,
    pub cost_usd: Option<f64>,
    pub tokens_in: Option<u64>,
    pub tokens_out: Option<u64>,
}

pub fn parse_cli_stream_json_line(line: &str) -> Option<StreamLineParsed> {
    let v: Value = serde_json::from_str(line.trim()).ok()?;
    let mut out = StreamLineParsed::default();

    if let Some(sid) = v.get("session_id").or_else(|| v.get("thread_id")).and_then(|x| x.as_str()) {
        if !sid.is_empty() {
            out.session_id = Some(sid.to_string());
        }
    }
    if let Some(cost) = v.get("total_cost_usd").and_then(|x| x.as_f64()) {
        out.cost_usd = Some(cost);
    }
    if let Some(usage) = v.get("usage") {
        out.tokens_in = usage.get("input_tokens").and_then(|x| x.as_u64());
        out.tokens_out = usage.get("output_tokens").and_then(|x| x.as_u64());
    }

    match v.get("type").and_then(|t| t.as_str()).unwrap_or_default() {
        "result" => {
            if let Some(res) = v.get("result").and_then(|x| x.as_str()) {
                out.final_text = Some(res.to_string());
            }
        }
        "assistant" => {
            if let Some(arr) = v.pointer("/message/content").and_then(|x| x.as_array()) {
                let mut text_parts = Vec::new();
                for item in arr {
                    if item.get("type").and_then(|t| t.as_str()) == Some("text") {
                        if let Some(t) = item.get("text").and_then(|x| x.as_str()) {
                            text_parts.push(t);
                        }
                    }
                }
                if !text_parts.is_empty() {
                    out.delta_text = Some(text_parts.join("\n"));
                }
            }
        }
        "content_block_delta" => {
            if let Some(t) = v.pointer("/delta/text").and_then(|x| x.as_str()) {
                out.delta_text = Some(t.to_string());
            }
        }
        // Codex JSONL events
        "item.completed" | "agent_message" => {
            if let Some(t) = v
                .pointer("/item/text")
                .or_else(|| v.get("text"))
                .and_then(|x| x.as_str())
            {
                out.delta_text = Some(t.to_string());
            }
        }
        _ => {}
    }

    Some(out)
}

async fn run_cli_adapter(
    profile: &IdentityProfile,
    prompt: &str,
    config: &DaemonConfig,
    ctx: &TurnContext<'_>,
) -> Result<ProviderResult> {
    let runtime = profile.runtime.as_ref().unwrap();
    let cmd_name = runtime
        .command
        .as_deref()
        .or(profile.provider.as_deref())
        .ok_or_else(|| anyhow!("missing CLI command for '{}'", profile.aid))?;

    let workspace = runtime
        .workspace
        .as_deref()
        .or(config.default_workspace.as_deref());

    let before_diff = match workspace {
        Some(cwd) if std::path::Path::new(cwd).join(".git").exists() => git_diff_text(cwd).await,
        _ => String::new(),
    };

    let started = Instant::now();
    let is_claude = cmd_name == "claude";
    let is_codex = cmd_name == "codex";

    let mut cmd = if cfg!(windows) && (is_codex || cmd_name.ends_with(".ps1")) {
        let mut c = Command::new("pwsh");
        c.arg("-NoProfile").arg("-Command");
        let full = if is_codex {
            format!("codex exec --json {}", shell_quote_pwsh(prompt))
        } else {
            format!("{cmd_name} {}", shell_quote_pwsh(prompt))
        };
        c.arg(full);
        c
    } else {
        let mut c = Command::new(cmd_name);
        if !runtime.args.is_empty() {
            c.args(&runtime.args).arg(prompt);
        } else if is_claude {
            c.arg("-p")
                .arg(prompt)
                .arg("--output-format")
                .arg("stream-json")
                .arg("--verbose");
            if let Some(sid) = ctx.existing_session_id {
                c.arg("--resume").arg(sid);
            }
            if runtime.permission_mode == PermissionMode::ReadOnly {
                c.arg("--permission-mode").arg("plan");
            }
        } else if is_codex {
            c.arg("exec").arg("--json").arg(prompt);
        } else {
            c.arg(prompt);
        }
        c
    };

    if let Some(cwd) = workspace {
        if std::path::Path::new(cwd).exists() {
            cmd.current_dir(cwd);
        }
    }
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());

    let mut child = cmd.spawn().map_err(|e| anyhow!("failed to spawn '{cmd_name}': {e}"))?;
    let stdout = child.stdout.take().ok_or_else(|| anyhow!("failed to capture stdout"))?;
    let mut reader = BufReader::new(stdout).lines();

    let mut plain_lines: Vec<String> = Vec::new();
    let mut streamed_chunks: Vec<String> = Vec::new();
    let mut final_result_text: Option<String> = None;
    let mut session_id: Option<String> = None;
    let mut cost_usd: Option<f64> = None;
    let mut tokens_in: Option<u64> = None;
    let mut tokens_out: Option<u64> = None;

    let read_fut = async {
        while let Ok(Some(line)) = reader.next_line().await {
            if let Some(parsed) = parse_cli_stream_json_line(&line) {
                if parsed.session_id.is_some() {
                    session_id = parsed.session_id;
                }
                if parsed.cost_usd.is_some() {
                    cost_usd = parsed.cost_usd;
                }
                if parsed.tokens_in.is_some() {
                    tokens_in = parsed.tokens_in;
                }
                if parsed.tokens_out.is_some() {
                    tokens_out = parsed.tokens_out;
                }
                if let Some(delta) = parsed.delta_text {
                    if !delta.is_empty() {
                        streamed_chunks.push(delta.clone());
                        let _ = ctx
                            .stream_tx
                            .send(WsClientFrame::Stream {
                                chat_id: ctx.chat_id.to_string(),
                                stream_id: ctx.stream_id.to_string(),
                                delta,
                                done: false,
                            })
                            .await;
                    }
                }
                if let Some(fin) = parsed.final_text {
                    final_result_text = Some(fin);
                }
            } else if !line.trim().is_empty() {
                plain_lines.push(line);
            }
        }
    };

    if tokio::time::timeout(std::time::Duration::from_secs(180), read_fut)
        .await
        .is_err()
    {
        let _ = child.kill().await;
        bail!("CLI '{cmd_name}' timed out after 180s");
    }

    let output = child.wait_with_output().await?;
    let elapsed = started.elapsed().as_millis() as u64;
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();

    let raw_text = final_result_text
        .or_else(|| {
            if !streamed_chunks.is_empty() {
                Some(streamed_chunks.join("\n"))
            } else if !plain_lines.is_empty() {
                Some(plain_lines.join("\n"))
            } else {
                None
            }
        })
        .unwrap_or_default();

    if !output.status.success() && raw_text.is_empty() {
        bail!("CLI '{cmd_name}' exited with {}: {stderr}", output.status);
    }

    let extra_blocks = capture_git_diff_blocks(workspace, &before_diff).await;
    let resume_note = if ctx.existing_session_id.is_some() {
        " · sessão retomada"
    } else if session_id.is_some() {
        " · sessão salva"
    } else {
        ""
    };

    Ok(ProviderResult {
        raw_text: if raw_text.is_empty() { stderr } else { raw_text },
        model: profile.model.clone(),
        cost_usd,
        tokens_in,
        tokens_out,
        latency_ms: Some(elapsed),
        session_id,
        extra_blocks,
        tool_trace: Some(ContentBlock::ToolTrace {
            block_id: format!("blk_{}", Ulid::new()),
            tool: format!("cli:{cmd_name}"),
            summary: format!("Executado em {}ms (exit={}){resume_note}", elapsed, output.status),
            duration_ms: Some(elapsed),
            ok: output.status.success(),
        }),
    })
}

async fn run_api_adapter(
    http: &reqwest::Client,
    profile: &IdentityProfile,
    provider: &str,
    prompt: &str,
    config: &DaemonConfig,
) -> Result<ProviderResult> {
    let runtime = profile.runtime.as_ref().unwrap();
    let started = Instant::now();

    match provider {
        "anthropic" | "claude" => {
            let api_key = std::env::var("ANTHROPIC_API_KEY")
                .map_err(|_| anyhow!("ANTHROPIC_API_KEY not set in environment"))?;
            let model = profile
                .model
                .clone()
                .unwrap_or_else(|| "claude-sonnet-4-6".into());
            let endpoint = runtime
                .endpoint
                .as_deref()
                .unwrap_or("https://api.anthropic.com/v1/messages");
            let resp: Value = http
                .post(endpoint)
                .header("x-api-key", api_key)
                .header("anthropic-version", "2023-06-01")
                .json(&json!({
                    "model": model,
                    "max_tokens": 1024,
                    "messages": [{ "role": "user", "content": prompt }]
                }))
                .send()
                .await?
                .error_for_status()?
                .json()
                .await?;
            let text = resp["content"][0]["text"]
                .as_str()
                .unwrap_or_default()
                .to_string();
            let elapsed = started.elapsed().as_millis() as u64;
            Ok(ProviderResult {
                raw_text: text,
                model: Some(model),
                cost_usd: None,
                tokens_in: resp.pointer("/usage/input_tokens").and_then(|v| v.as_u64()),
                tokens_out: resp.pointer("/usage/output_tokens").and_then(|v| v.as_u64()),
                latency_ms: Some(elapsed),
                session_id: None,
                extra_blocks: Vec::new(),
                tool_trace: Some(trace_block("api:anthropic", elapsed)),
            })
        }
        "google" | "gemini" => {
            let api_key = std::env::var("GEMINI_API_KEY")
                .map_err(|_| anyhow!("GEMINI_API_KEY not set in environment"))?;
            let model = profile
                .model
                .clone()
                .unwrap_or_else(|| "gemini-2.5-flash".into());
            let endpoint = runtime.endpoint.clone().unwrap_or_else(|| {
                format!(
                    "https://generativelanguage.googleapis.com/v1beta/models/{model}:generateContent?key={api_key}"
                )
            });
            let resp: Value = http
                .post(&endpoint)
                .json(&json!({
                    "contents": [{ "parts": [{ "text": prompt }] }]
                }))
                .send()
                .await?
                .error_for_status()?
                .json()
                .await?;
            let text = resp["candidates"][0]["content"]["parts"][0]["text"]
                .as_str()
                .unwrap_or_default()
                .to_string();
            let elapsed = started.elapsed().as_millis() as u64;
            Ok(ProviderResult {
                raw_text: text,
                model: Some(model),
                cost_usd: None,
                tokens_in: resp
                    .pointer("/usageMetadata/promptTokenCount")
                    .and_then(|v| v.as_u64()),
                tokens_out: resp
                    .pointer("/usageMetadata/candidatesTokenCount")
                    .and_then(|v| v.as_u64()),
                latency_ms: Some(elapsed),
                session_id: None,
                extra_blocks: Vec::new(),
                tool_trace: Some(trace_block("api:gemini", elapsed)),
            })
        }
        "openai" | "codex" | "xai" | "grok" | "ollama" | "openai-compatible" => {
            let (default_endpoint, key_env, default_model, key_optional) = match provider {
                "xai" | "grok" => (
                    "https://api.x.ai/v1/chat/completions",
                    "XAI_API_KEY",
                    "grok-3",
                    false,
                ),
                "ollama" | "openai-compatible" => (
                    config
                        .ollama_base_url
                        .as_deref()
                        .unwrap_or("http://127.0.0.1:11434/v1/chat/completions"),
                    "OLLAMA_API_KEY",
                    "qwen2.5-coder",
                    true,
                ),
                _ => (
                    "https://api.openai.com/v1/chat/completions",
                    "OPENAI_API_KEY",
                    "gpt-4.1-mini",
                    false,
                ),
            };
            let endpoint = runtime.endpoint.as_deref().unwrap_or(default_endpoint);
            let model = profile
                .model
                .clone()
                .unwrap_or_else(|| default_model.to_string());
            let api_key = match std::env::var(key_env) {
                Ok(k) => Some(k),
                Err(_) if key_optional => None,
                Err(_) => bail!("{key_env} not set in environment"),
            };

            let mut req = http.post(endpoint).json(&json!({
                "model": model,
                "messages": [{ "role": "user", "content": prompt }]
            }));
            if let Some(k) = api_key {
                req = req.bearer_auth(k);
            }
            let resp: Value = req.send().await?.error_for_status()?.json().await?;
            let text = resp["choices"][0]["message"]["content"]
                .as_str()
                .unwrap_or_default()
                .to_string();
            let elapsed = started.elapsed().as_millis() as u64;
            Ok(ProviderResult {
                raw_text: text,
                model: Some(model),
                cost_usd: if key_optional { Some(0.0) } else { None },
                tokens_in: resp.pointer("/usage/prompt_tokens").and_then(|v| v.as_u64()),
                tokens_out: resp
                    .pointer("/usage/completion_tokens")
                    .and_then(|v| v.as_u64()),
                latency_ms: Some(elapsed),
                session_id: None,
                extra_blocks: Vec::new(),
                tool_trace: Some(trace_block(&format!("api:{provider}"), elapsed)),
            })
        }
        other => bail!("unsupported API provider '{other}'"),
    }
}

fn trace_block(tool: &str, elapsed: u64) -> ContentBlock {
    ContentBlock::ToolTrace {
        block_id: format!("blk_{}", Ulid::new()),
        tool: tool.to_string(),
        summary: format!("Resposta recebida em {elapsed}ms"),
        duration_ms: Some(elapsed),
        ok: true,
    }
}

fn shell_quote_pwsh(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}
