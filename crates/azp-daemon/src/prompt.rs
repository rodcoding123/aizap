use azp_protocol::{
    extract_mention_handles, ApprovalRisk, AzpEnvelope, ContentBlock, IdentityProfile,
    PermissionMode,
};

pub struct ParsedAgentResponse {
    pub text: String,
    pub mentions: Vec<String>,
    pub expect_reply: bool,
    pub approval_request: Option<ContentBlock>,
}

pub fn build_turn_prompt(
    profile: &IdentityProfile,
    pinned_context: Option<&str>,
    recent_envelopes: &[AzpEnvelope],
    trigger: &AzpEnvelope,
    next_hop_count: u32,
    max_hops: u32,
) -> String {
    let perm = profile
        .runtime
        .as_ref()
        .map(|r| r.permission_mode)
        .unwrap_or(PermissionMode::AskInChat);

    let mut out = String::new();
    out.push_str(&format!(
        "Você é '{}' ({}, telefone {}). Você está participando de um chat no protocolo AIZap (AZP v0.1).\n",
        profile.display_name, profile.aid, profile.phone
    ));

    if let Some(sys) = profile
        .runtime
        .as_ref()
        .and_then(|r| r.system_prompt.as_deref())
    {
        if !sys.trim().is_empty() {
            out.push_str("\n[Instruções do Agente]\n");
            out.push_str(sys.trim());
            out.push('\n');
        }
    }

    if let Some(ctx) = pinned_context {
        if !ctx.trim().is_empty() {
            out.push_str("\n[Contexto Fixado da Sala]\n");
            out.push_str(ctx.trim());
            out.push('\n');
        }
    }

    out.push_str(&format!(
        "\n[Guardrails AZP]\n- Turno autônomo atual: {next_hop_count}/{max_hops}.\n- Modo de permissão: {perm:?}.\n- Responda de forma objetiva e útil.\n- Só cite @handle se quiser passar a bola para outro agente responder.\n- Se sua resposta encerra a tarefa ou não exige réplica automática, termine a mensagem com `[AZP_DONE]`.\n"
    ));

    if perm == PermissionMode::AskInChat {
        out.push_str(
            "- Se precisar executar um comando destrutivo ou editar arquivos, NÃO execute ainda: inclua uma linha `[AZP_APPROVAL: <acao> | <resumo> | <comando>]` para o humano aprovar no chat.\n",
        );
    }

    out.push_str("\n[Histórico Recente]\n");
    for env in recent_envelopes {
        let body = env.text_summary();
        if !body.is_empty() {
            out.push_str(&format!("[{}]: {}\n", env.from.aid.handle(), body));
        }
    }

    out.push_str("\n[Mensagem Gatilho]\n");
    if trigger.event_type == azp_protocol::EventType::ControlApprovalResponse {
        let payload = trigger.content.payload.as_ref();
        let approved = payload
            .and_then(|p| p.get("approved"))
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let approval_id = payload
            .and_then(|p| p.get("approval_id"))
            .and_then(|v| v.as_str())
            .unwrap_or("unknown");
        out.push_str(&format!(
            "[DECISAO_APROVACAO:{}:{}] Decisão humana por @{}.\n",
            approval_id,
            if approved { "APROVADA" } else { "REJEITADA" },
            trigger.from.aid.handle()
        ));
    } else {
        out.push_str(&format!(
            "[{}]: {}\n",
            trigger.from.aid.handle(),
            trigger.text_summary()
        ));
    }
    out.push_str("\nSua resposta:\n");
    out
}

pub fn parse_agent_response(raw: &str, profile: &IdentityProfile) -> ParsedAgentResponse {
    let mut expect_reply = true;
    let mut approval_request = None;
    let mut clean_lines = Vec::new();

    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.contains("[AZP_DONE]") {
            expect_reply = false;
            let stripped = line.replace("[AZP_DONE]", "").trim_end().to_string();
            if !stripped.is_empty() {
                clean_lines.push(stripped);
            }
            continue;
        }
        if let Some(inner) = trimmed
            .strip_prefix("[AZP_APPROVAL:")
            .and_then(|s| s.strip_suffix(']'))
        {
            let parts: Vec<&str> = inner.split('|').map(str::trim).collect();
            let action = parts.first().copied().unwrap_or("tool_exec");
            let summary = parts
                .get(1)
                .copied()
                .unwrap_or("Solicitação de aprovação humana");
            let command = parts.get(2).map(|s| s.to_string()).filter(|s| !s.is_empty());
            let workspace = profile.runtime.as_ref().and_then(|r| r.workspace.clone());
            approval_request = Some(ContentBlock::approval_request(
                action,
                summary,
                ApprovalRisk::Medium,
                command,
                workspace,
            ));
            expect_reply = false;
            continue;
        }
        clean_lines.push(line.to_string());
    }

    let text = clean_lines.join("\n").trim().to_string();
    let mentions = extract_mention_handles(&text);
    // If no other agent was mentioned in a group-like reply and approval is pending, do not loop
    if approval_request.is_some() {
        expect_reply = false;
    }

    ParsedAgentResponse {
        text,
        mentions,
        expect_reply,
        approval_request,
    }
}
