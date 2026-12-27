use crate::DaemonConfig;
use anyhow::{anyhow, bail, Result};
use azp_protocol::{AdapterKind, ContentBlock, IdentityProfile, PermissionMode};
use serde_json::{json, Value};
use std::time::Instant;
use tokio::process::Command;
use ulid::Ulid;

pub struct ProviderResult {
    pub raw_text: String,
    pub model: Option<String>,
    pub cost_usd: Option<f64>,
    pub tool_trace: Option<ContentBlock>,
}

pub async fn execute_agent_turn(
    http: &reqwest::Client,
    profile: &IdentityProfile,
    prompt: &str,
    config: &DaemonConfig,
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
        AdapterKind::CliDaemon => run_cli_adapter(profile, prompt, config).await,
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
            format!(
                "Entendido — ação cancelada conforme sua rejeição. Nenhuma alteração foi feita no workspace. [AZP_DONE]"
            )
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
        tool_trace: Some(ContentBlock::ToolTrace {
            block_id: format!("blk_{}", Ulid::new()),
            tool: "demo_sim".into(),
            summary: "Turno simulado localmente (custo $0)".into(),
            duration_ms: Some(15),
            ok: true,
        }),
    }
}

async fn run_cli_adapter(
    profile: &IdentityProfile,
    prompt: &str,
    config: &DaemonConfig,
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

    let started = Instant::now();
    let mut cmd = if cfg!(windows) && (cmd_name == "codex" || cmd_name.ends_with(".ps1")) {
        let mut c = Command::new("pwsh");
        c.arg("-NoProfile").arg("-Command");
        let full = match cmd_name {
            "codex" => format!("codex exec {}", shell_quote_pwsh(prompt)),
            other => format!("{other} {}", shell_quote_pwsh(prompt)),
        };
        c.arg(full);
        c
    } else {
        let mut c = Command::new(cmd_name);
        if !runtime.args.is_empty() {
            c.args(&runtime.args).arg(prompt);
        } else {
            match cmd_name {
                "claude" => {
                    c.arg("-p").arg(prompt).arg("--output-format").arg("text");
                    if runtime.permission_mode == PermissionMode::ReadOnly {
                        c.arg("--permission-mode").arg("plan");
                    }
                }
                "codex" => {
                    c.arg("exec").arg(prompt);
                }
                _ => {
                    c.arg(prompt);
                }
            }
        }
        c
    };

    if let Some(cwd) = workspace {
        if std::path::Path::new(cwd).exists() {
            cmd.current_dir(cwd);
        }
    }

    let output = tokio::time::timeout(std::time::Duration::from_secs(180), cmd.output())
        .await
        .map_err(|_| anyhow!("CLI '{cmd_name}' timed out after 180s"))??;

    let elapsed = started.elapsed().as_millis() as u64;
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();

    if !output.status.success() && stdout.is_empty() {
        bail!("CLI '{cmd_name}' exited with {}: {stderr}", output.status);
    }

    let text = if stdout.is_empty() { stderr } else { stdout };
    Ok(ProviderResult {
        raw_text: text,
        model: profile.model.clone(),
        cost_usd: None,
        tool_trace: Some(ContentBlock::ToolTrace {
            block_id: format!("blk_{}", Ulid::new()),
            tool: format!("cli:{cmd_name}"),
            summary: format!("Executado em {}ms (exit={})", elapsed, output.status),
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
            Ok(ProviderResult {
                raw_text: text,
                model: Some(model),
                cost_usd: None,
                tool_trace: Some(trace_block("api:anthropic", started)),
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
            Ok(ProviderResult {
                raw_text: text,
                model: Some(model),
                cost_usd: None,
                tool_trace: Some(trace_block("api:gemini", started)),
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
            Ok(ProviderResult {
                raw_text: text,
                model: Some(model),
                cost_usd: if key_optional { Some(0.0) } else { None },
                tool_trace: Some(trace_block(&format!("api:{provider}"), started)),
            })
        }
        other => bail!("unsupported API provider '{other}'"),
    }
}

fn trace_block(tool: &str, started: Instant) -> ContentBlock {
    let elapsed = started.elapsed().as_millis() as u64;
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
