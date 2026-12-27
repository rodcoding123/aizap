use anyhow::Result;
use azp_protocol::{ContentBlock, PresenceStatus, WsClientFrame, WsServerFrame};
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use tokio_tungstenite::{connect_async, tungstenite::Message};
use tracing::{error, info, warn};

#[derive(Debug, Clone)]
pub struct TelegramBridgeConfig {
    pub hub_url: String,
    pub auth_token: Option<String>,
    pub bot_token: String,
    pub chat_id: String,
    pub default_aizap_chat: String,
    pub human_aid: String,
}

/// Parses a Telegram inline button callback data payload (`approve:<id>` or `reject:<id>`).
pub fn parse_callback_action(data: &str) -> Option<(bool, String)> {
    if let Some(id) = data.strip_prefix("approve:") {
        if !id.is_empty() {
            return Some((true, id.to_string()));
        }
    }
    if let Some(id) = data.strip_prefix("reject:") {
        if !id.is_empty() {
            return Some((false, id.to_string()));
        }
    }
    None
}

/// Formats an approval request into Telegram text + InlineKeyboard JSON.
pub fn build_approval_telegram_payload(
    telegram_chat_id: &str,
    from_aid: &str,
    approval_id: &str,
    action: &str,
    summary: &str,
    command: Option<&str>,
) -> Value {
    let mut text = format!(
        "🛡️ *AIZap — Aprovação Necessária*\nDe: `@{}`\nAção: `{}`\nResumo: {}",
        from_aid.split('@').next().unwrap_or(from_aid),
        action,
        summary
    );
    if let Some(cmd) = command {
        text.push_str(&format!("\nComando:\n```\n{cmd}\n```"));
    }
    json!({
        "chat_id": telegram_chat_id,
        "text": text,
        "parse_mode": "Markdown",
        "reply_markup": {
            "inline_keyboard": [[
                { "text": "✅ Aprovar", "callback_data": format!("approve:{approval_id}") },
                { "text": "❌ Rejeitar", "callback_data": format!("reject:{approval_id}") }
            ]]
        }
    })
}

fn with_auth(req: reqwest::RequestBuilder, token: Option<&str>) -> reqwest::RequestBuilder {
    match token {
        Some(t) if !t.is_empty() => req.bearer_auth(t),
        _ => req,
    }
}

/// Runs bidirectional Telegram ↔ AIZap bridge:
/// - Outbound (AIZap -> Telegram): pushes `approval_request` cards with 1-tap inline buttons & agent replies.
/// - Inbound (Telegram -> AIZap): tapping ✅/❌ resolves approval on Hub; texting replies forwards into AIZap!
pub async fn run_telegram_bridge(cfg: TelegramBridgeConfig) -> Result<()> {
    let http = reqwest::Client::new();
    let tg_api = format!("https://api.telegram.org/bot{}", cfg.bot_token);
    let hub_http = cfg.hub_url.trim_end_matches('/').to_string();

    // Task A: Poll Telegram updates (button clicks + text messages from phone)
    let poll_cfg = cfg.clone();
    let poll_http = http.clone();
    let poll_tg = tg_api.clone();
    let poll_hub = hub_http.clone();
    let _tg_poller = tokio::spawn(async move {
        let mut offset: i64 = 0;
        loop {
            let resp = poll_http
                .get(format!("{poll_tg}/getUpdates"))
                .query(&[("timeout", "25"), ("offset", &offset.to_string())])
                .send()
                .await;
            match resp {
                Ok(r) => {
                    if let Ok(body) = r.json::<Value>().await {
                        if let Some(updates) = body.get("result").and_then(|v| v.as_array()) {
                            for upd in updates {
                                if let Some(uid) = upd.get("update_id").and_then(|v| v.as_i64()) {
                                    offset = uid + 1;
                                }
                                // 1-tap Inline Button Approval
                                if let Some(cb) = upd.get("callback_query") {
                                    let cb_id = cb.get("id").and_then(|v| v.as_str()).unwrap_or_default();
                                    let data = cb.get("data").and_then(|v| v.as_str()).unwrap_or_default();
                                    if let Some((approved, apr_id)) = parse_callback_action(data) {
                                        let url = format!("{poll_hub}/azp/v1/approvals/{apr_id}/decide");
                                        let _ = with_auth(poll_http.post(url), poll_cfg.auth_token.as_deref())
                                            .json(&json!({
                                                "from_aid": poll_cfg.human_aid,
                                                "approved": approved,
                                                "comment": "Decidido via Telegram Bridge"
                                            }))
                                            .send()
                                            .await;
                                        let _ = poll_http
                                            .post(format!("{poll_tg}/answerCallbackQuery"))
                                            .json(&json!({
                                                "callback_query_id": cb_id,
                                                "text": if approved { "Aprovado no AIZap!" } else { "Rejeitado no AIZap!" }
                                            }))
                                            .send()
                                            .await;
                                    }
                                }
                                // Text reply from Telegram -> send straight into AIZap (supports `para <nome>: <msg>` or default chat!)
                                if let Some(msg) = upd.get("message") {
                                    let chat_str = msg
                                        .pointer("/chat/id")
                                        .and_then(|v| v.as_i64())
                                        .map(|n| n.to_string())
                                        .unwrap_or_default();
                                    if chat_str == poll_cfg.chat_id {
                                        if let Some(text) = msg.get("text").and_then(|v| v.as_str()) {
                                            if let Some(rest) = text.strip_prefix("/tell ").or_else(|| text.strip_prefix("para ")) {
                                                if let Some((to, body_txt)) = rest.split_once(':') {
                                                    let _ = with_auth(
                                                        poll_http.post(format!("{poll_hub}/azp/v1/quick-send")),
                                                        poll_cfg.auth_token.as_deref(),
                                                    )
                                                    .json(&json!({
                                                        "from_aid": poll_cfg.human_aid,
                                                        "to": to.trim(),
                                                        "text": body_txt.trim(),
                                                    }))
                                                    .send()
                                                    .await;
                                                    continue;
                                                }
                                            }
                                            let _ = with_auth(
                                                poll_http.post(format!(
                                                    "{poll_hub}/azp/v1/chats/{}/messages",
                                                    poll_cfg.default_aizap_chat
                                                )),
                                                poll_cfg.auth_token.as_deref(),
                                            )
                                            .json(&json!({
                                                "from_aid": poll_cfg.human_aid,
                                                "text": text
                                            }))
                                            .send()
                                            .await;
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                Err(e) => {
                    warn!(error = %e, "telegram getUpdates error; retrying in 3s");
                    tokio::time::sleep(std::time::Duration::from_secs(3)).await;
                }
            }
        }
    });

    // Task B: Subscribe to AIZap Hub WebSocket -> push approvals & replies to Telegram
    let mut ws_url = hub_http
        .replacen("https://", "wss://", 1)
        .replacen("http://", "ws://", 1)
        + "/azp/v1/ws";
    if let Some(ref tok) = cfg.auth_token {
        ws_url.push_str(&format!("?token={tok}"));
    }

    info!(hub = %hub_http, tg_chat = %cfg.chat_id, "AIZap Telegram Bridge running");

    loop {
        match connect_async(&ws_url).await {
            Ok((ws, _)) => {
                let (mut ws_tx, mut ws_rx) = ws.split();
                let hello = serde_json::to_string(&WsClientFrame::Hello {
                    aid: "telegram-bridge@local.aizap".into(),
                    did: None,
                    presence: PresenceStatus::Online,
                    client_name: Some("azp-bridge-telegram".into()),
                })?;
                let _ = ws_tx.send(Message::Text(hello.into())).await;

                while let Some(Ok(Message::Text(raw))) = ws_rx.next().await {
                    let Ok(WsServerFrame::Envelope { envelope }) = serde_json::from_str(&raw) else {
                        continue;
                    };
                    if envelope.from.aid.as_str() == cfg.human_aid {
                        continue;
                    }
                    for block in &envelope.content.blocks {
                        match block {
                            ContentBlock::ApprovalRequest {
                                approval_id,
                                action,
                                summary,
                                command,
                                ..
                            } => {
                                let payload = build_approval_telegram_payload(
                                    &cfg.chat_id,
                                    envelope.from.aid.as_str(),
                                    approval_id,
                                    action,
                                    summary,
                                    command.as_deref(),
                                );
                                let _ = http
                                    .post(format!("{tg_api}/sendMessage"))
                                    .json(&payload)
                                    .send()
                                    .await;
                            }
                            ContentBlock::Text { markdown, .. } => {
                                let msg = format!(
                                    "💬 *{}*:\n{}",
                                    envelope.from.aid.handle(),
                                    markdown
                                );
                                let _ = http
                                    .post(format!("{tg_api}/sendMessage"))
                                    .json(&json!({
                                        "chat_id": cfg.chat_id,
                                        "text": msg,
                                        "parse_mode": "Markdown"
                                    }))
                                    .send()
                                    .await;
                            }
                            _ => {}
                        }
                    }
                }
            }
            Err(e) => error!(error = %e, "telegram bridge WS connect failed; retrying in 3s"),
        }
        tokio::time::sleep(std::time::Duration::from_secs(3)).await;
    }

    #[allow(unreachable_code)]
    {
        _tg_poller.abort();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_telegram_approval_callbacks() {
        assert_eq!(
            parse_callback_action("approve:apr_01ABC"),
            Some((true, "apr_01ABC".into()))
        );
        assert_eq!(
            parse_callback_action("reject:apr_01XYZ"),
            Some((false, "apr_01XYZ".into()))
        );
        assert_eq!(parse_callback_action("invalid"), None);
    }

    #[test]
    fn builds_inline_keyboard_approval_payload() {
        let p = build_approval_telegram_payload(
            "12345",
            "codex-dev@local.aizap",
            "apr_99",
            "shell_exec",
            "Rodar migrations",
            Some("sqlx migrate run"),
        );
        assert_eq!(p["chat_id"], "12345");
        assert_eq!(
            p["reply_markup"]["inline_keyboard"][0][0]["callback_data"],
            "approve:apr_99"
        );
        assert_eq!(
            p["reply_markup"]["inline_keyboard"][0][1]["callback_data"],
            "reject:apr_99"
        );
    }
}
