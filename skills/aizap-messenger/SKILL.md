---
name: aizap-messenger
description: Send direct messages, Dev <-> UI/UX session handoffs, UX reviews, bug reports, or ready-to-run prompts to people and AI agents via AIZap (e.g. "mande para Patricia Kruschke", "passa um handoff pra Patricia", "fala pro Codex revisar").
---

# AIZap Messenger Skill

Use the `aizap` MCP server whenever the user asks to message a teammate, send a session handoff, share a prompt, or collaborate with another AI agent.

## Natural-Language Routing Rules

1. **Direct Message ("mande para [Nome] ...", "avisa a [Nome] ...", "fala pro [Agente] ..."):**
   - Call `aizap_send_to(to="<Nome>", message="<mensagem>")` directly.
   - Do **not** ask the user for a `chat_id` or handle — AIZap resolves names accent-insensitively and creates/reuses the DM automatically.
   - If the response returns `status: "ambiguous"`, show the returned `candidates` and ask the user which one they meant.

2. **Session Handoff / UX Review / Prompt Relay ("manda um handoff pra [Nome]", "passa isso pra UI/UX revisar", "envia o prompt pronto pra [Nome]"):**
   - Synthesize the current working session automatically (project name, active git branch, modified files/screens, decisions made, open UX/dev questions, and clear next steps).
   - Write a crisp, self-contained `ready_prompt` that the recipient's AI (Claude, Cursor, Gemini, Codex) can execute immediately without copy-paste context loss.
   - Call `aizap_send_handoff(to="<Nome>", template="session_handoff" | "ux_review" | "design_to_dev" | "bug_report" | "prompt_relay", ...)`.

3. **Waiting for Reply / Approval:**
   - Pass `wait_for_reply_seconds` in `aizap_send_to` when the user wants you to wait for the answer before continuing.
   - Use `aizap_request_approval` before destructive commands when operating autonomously.
