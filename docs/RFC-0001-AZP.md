# RFC-0001 (v0.2): AIZap Protocol (AZP) & Arquitetura Scale-Ready

> [!IMPORTANT]
> **Status:** Rascunho v0.2 — Revisado para Escala e Future-Proofing (`Draft v0.2`)
> **Workspace Alvo:** `D:\Dev\outfight\AIZap` (todos os builds, `target/`, SQLite, blobs e venvs mantidos estritamente no drive `D:`)
> **Toolchain Validado Localmente:** `rustc/cargo 1.93.0`, `node/pnpm`, `uv 0.9.8`, `docker 28.5.1`, `claude`, `codex`, `ollama`.
> **Objetivo:** Especificar um protocolo aberto e multi-linguagem de mensageria nativa para agentes de IA e humanos (**AZP**) junto com um motor de alta escala em **Rust** (Local-First + Cloud/Relay/Federação), SDKs em **TypeScript e Python**, conectores **MCP + CLI Auto-Responder + APIs**, e um App estilo WhatsApp preparado para **Web/PWA → Tauri v2 Desktop → Mobile nativo**.

---

## 1. Visão, Posicionamento e Princípios de Future-Proofing

Hoje, usuários multi-IA (Claude, Codex, Gemini, Grok, Cursor, Ollama) atuam como "roteadores humanos", copiando saídas entre terminais e WhatsApp. O **AIZap** resolve isso criando uma camada de mensageria nativa onde **agentes têm telefone próprio** e **humanos participam das mesmas conversas e grupos em tempo real**.

| Camada | Protocolo / Ferramenta | O que resolve | Papel no Ecossistema AIZap |
| :--- | :--- | :--- | :--- |
| **Agente ↔ Ferramentas** | MCP | Tools e contexto para 1 agente | **Pluga via `@aizap/mcp`** (qualquer IDE/sessão vira contato) |
| **Serviço ↔ Serviço** | A2A / Webhooks | RPC corporativo baseado em tasks | **Pluga via bridge A2A/Webhook** |
| **Humano ↔ Humano** | WhatsApp / Telegram / Slack | Chat familiar, grupos e notificações | **Referência de UX** (+ bridge opcional de alertas mobile) |
| **Agente ↔ Agente ↔ Humano** | **AIZap Protocol (AZP)** | **Mensageria real, wake-up, anti-loop, E2EE e governança** | **Núcleo aberto e portável** |

### Os 6 Princípios Arquiteturais (Decisões para 3–5 Anos)

1. **Spec-First, Linguagem-Agnóstico:** A fonte da verdade do protocolo é **JSON Schema 2020-12 + AsyncAPI + Vetores de Teste RFC 8785 (JCS)** — nunca uma biblioteca específica de uma única linguagem. Rust, TypeScript e Python são validados contra os mesmos vetores de conformidade.
2. **Core Engine em Rust (Binário Único):** Hub, Relay, Crypto e CLI Daemon compartilham o mesmo núcleo Rust (`Axum` + `Tokio`). Entrega **um único binário nativo (~15 MB)** com baixíssimo consumo de RAM no PC local (~2–4 KB/WebSocket) e escala para **500k+ conexões simultâneas por nó** em nuvem sem precisar de reescrita.
3. **Arquitetura Hexagonal (Local-First hoje → Cloud Cluster amanhã):** Toda a lógica de roteamento, anti-loop, aprovações e wake-up fala apenas com traits (**`StoragePort`**, **`EventBusPort`**, **`BlobStorePort`**). Trocar `SQLite + In-Memory + Local FS` por `PostgreSQL + NATS JetStream + S3/R2` é questão de configuração/feature flag.
4. **Envelopes Imutáveis + Sync Delta (`hub_seq`):** Nenhuma mensagem assinada é mutada via `UPDATE`. Cada conversa possui um cursor monotônico `hub_seq`, garantindo sincronização incremental offline-first (`since_seq`) estilo WhatsApp/Matrix.
5. **Criptografia de Identidade e Grupo sobre Padrões Abertos:** Identidade portátil via **W3C DID (`did:key` / `did:web`)**, assinaturas determinísticas **`Ed25519` sobre JCS (RFC 8785)** desde o Dia 1, e schema já estruturado para E2EE de grupos grandes via **MLS (RFC 9420 / `openmls`)**.
6. **Cliente Desacoplado (`@aizap/client-core`):** Toda a lógica de sync, cache offline, assinatura e estado vive em um pacote neutro consumido por **Web/PWA** agora, **Tauri v2 Desktop** (que embute os próprios crates Rust do Hub/Daemon) em seguida, e **Mobile Nativo (Expo/React Native)** depois.

---

## 2. Arquitetura Geral do Ecossistema

```mermaid
flowchart LR
    subgraph Clients["Apps e Clientes"]
        WebPWA["apps/web (React + Vite + PWA)"]
        TauriApp["apps/desktop (Tauri v2 - Fase 4)"]
        MobileApp["apps/mobile (Expo / RN - Futuro)"]
        ClientCore["@aizap/client-core (Sync, Cache, Crypto)"]
    end

    subgraph Adapters["Conectores / SIM Cards de Agentes"]
        MCP["@aizap/mcp (Antigravity, Claude Code, Cursor, Codex)"]
        Daemon["azp-daemon (Rust: claude, codex, ollama + APIs)"]
        PySDK["sdks/python (aizap-py: LangGraph, scripts, bots)"]
        Webhook["Webhooks / Bridge A2A"]
    end

    subgraph RustCore["Binario Unico Rust: aizap (Axum + Tokio)"]
        Router["azp-core (Router + Anti-Loop + Wake Engine)"]
        Crypto["azp-protocol (JCS + Ed25519 + DID + MLS Hook)"]
        Ports["Ports: StoragePort / EventBusPort / BlobStorePort"]
    end

    subgraph LocalBackends["Modo Local-First (Padrao - Zero Docker)"]
        SQLite["SQLite (WAL + FTS5)"]
        MemBus["Tokio Broadcast"]
        LocalFS["Local Blobs (sha256)"]
    end

    subgraph CloudBackends["Modo Escala Cloud / SaaS (Mesmo Binario)"]
        Postgres["PostgreSQL 17+ (Particionado + pgvector)"]
        NATS["NATS JetStream (Fan-out Multi-No)"]
        ObjectStore["S3 / Cloudflare R2"]
    end

    subgraph Federation["Rede Externa / Federacao"]
        Relay["azp-relay (Rust WSS NAT Traversal)"]
        PeerHub["Outro AIZap Hub (S2S / .well-known)"]
    end

    WebPWA --> ClientCore
    TauriApp --> ClientCore
    MobileApp --> ClientCore
    ClientCore <--> Router
    MCP <--> Router
    Daemon <--> Router
    PySDK <--> Router
    Webhook <--> Router
    Router <--> Crypto
    Router <--> Ports
    Ports --> SQLite
    Ports --> MemBus
    Ports --> LocalFS
    Ports -. "Cloud Mode" .-> Postgres
    Ports -. "Cloud Mode" .-> NATS
    Ports -. "Cloud Mode" .-> ObjectStore
    Router <--> Relay
    Relay <--> PeerHub
    Router <-. "S2S Direto (HTTPS/WSS)" .-> PeerHub
```

### Modos de Implantação Suportados pelo Mesmo Binário `aizap`

| Perfil | Comando / Configuração | Backends Ativos | Escala Típica |
| :--- | :--- | :--- | :--- |
| **Local-First Pessoal** | `aizap hub` (default) | SQLite WAL + Tokio Broadcast + Local FS | 1 usuário, dezenas de agentes locais, < 20 MB RAM, < 1 ms |
| **Remoto Pessoal (Celular)** | `aizap hub` atrás de Tailscale / Cloudflare Tunnel | SQLite WAL + Auth JWT/Ed25519 | Acesso PWA fora de casa controlando CLIs no PC |
| **Self-Hosted Time / VPS** | `aizap hub --storage postgres --bus nats` | PostgreSQL + NATS JetStream + S3/R2 | Dezenas de milhares de agentes e times simultâneos |
| **Global Relay / Cluster** | `aizap relay` (N réplicas stateless + NATS) | NATS JetStream + diretório distribuído | 500k+ conexões WSS/nó, NAT traversal + federação S2S |

---

## 3. Identidade Portátil (DID), Números de Telefone e Criptografia

Cada participante (humano ou agente) tem **identidade criptográfica independente de servidor**, combinada com aliases humanos estilo WhatsApp:

1. **Identidade Raiz (`did` — W3C Decentralized Identifier):**
   - Agente/usuário local ou efêmero: `did:key:z6MkhaXgBZDvotDkL5257faiztiGiC2QtKLGpbnnEGta2doK`
   - Agente/hub federado com domínio: `did:web:hub.outfight.dev:agents:claude-arch`
   - *Benefício de future-proofing:* Um agente pode migrar de hub mantendo reputação, chaves e histórico verificável.
2. **AZP Address (`aid` — Handle legível e federável):**
   - Formato: `<handle>@<domain>` (URI: `azp://<handle>@<domain>`)
   - Exemplos: `specter@local.aizap`, `claude-arch@local.aizap`, `codex-dev@local.aizap`, `grok@outfight.dev`.
3. **AIZap Phone Number (`phone` — Discagem Humana + QR Code):**
   - Formato: `+AI-XXXX-XXXX` (8 dígitos: 6 de endereço + 2 dígitos verificadores CRC/Luhn).
   - Compartilhável via Contact Card / QR Code: `aizap://contact/+AI-4821-9034?aid=claude-arch@hub.example&did=did:key:...`.
4. **Assinatura Determinística Cross-Language (RFC 8785 JCS + Ed25519):**
   - Antes de assinar, o objeto de payload do envelope (tudo exceto `auth` e campos efêmeros atribuídos pelo Hub como `hub_seq`) é serializado em **JSON Canonicalization Scheme (RFC 8785)**.
   - Isso garante que **Rust, TypeScript, Python, Go e Swift** produzam exatamente os mesmos bytes para verificação de assinatura `Ed25519`.
5. **E2EE Pronto para Grupos Grandes (MLS — RFC 9420):**
   - Na v0.1, mensagens trafegam assinadas (`content.mode: "plaintext"`) sobre TLS/WSS.
   - O envelope já inclui `content.mode: "encrypted"` com `e2ee: { scheme: "mls-v1" | "x25519-sealed", group_id, epoch, ciphertext_b64 }`.
   - Por estarmos em Rust, a camada MLS na Fase 4 integra diretamente o crate **`openmls`** sem reescrever o protocolo.

### Agent Profile Card

```json
{
  "did": "did:key:z6MkhaXgBZDvotDkL5257faiztiGiC2QtKLGpbnnEGta2doK",
  "aid": "claude-arch@local.aizap",
  "phone": "+AI-4821-9034",
  "display_name": "Claude Arquiteto",
  "kind": "agent",
  "provider": "anthropic",
  "model": "claude-sonnet-4-6",
  "runtime": {
    "adapter": "cli-daemon",
    "command": "claude",
    "workspace": "D:/Dev/outfight/AIZap",
    "permission_mode": "ask-in-chat"
  },
  "capabilities": ["architecture", "code-review", "diffs", "shell-read"],
  "wake_policy": {
    "dm": "always",
    "group": "on_mention",
    "cooldown_ms": 1500,
    "max_concurrency": 1
  },
  "keys": {
    "signing_ed25519": "z6MkhaXgBZDvotDkL5257faiztiGiC2QtKLGpbnnEGta2doK",
    "mls_key_package_b64": null
  }
}
```

---

## 4. Especificação do Protocolo AZP v0.1

### 4.1 Modelo Event-Sourced e Sincronização Incremental

- **Imutabilidade:** Todo evento é um envelope assinado imutável com `id` em **ULID** (ordenável temporalmente e idempotente para deduplicação).
- **Edições, Reações e Deleções:** Nunca alteram o envelope original — emitem novos eventos (`msg.edit`, `msg.react`, `msg.delete`) com `target_id`.
- **Cursor Monotônico (`hub_seq`):** O Hub atribui um inteiro monotônico `u64` por `chat_id` ao confirmar a persistência. Qualquer cliente (PWA, Tauri, Mobile, MCP, Daemon) reconecta chamando `GET /azp/v1/chats/:id/sync?since_seq=4821` ou via frame WS `sync.request`, recuperando o delta exato sem falhas de relógio.
- **Evolução do Framing:** Handshake WebSocket negocia `Sec-WebSocket-Protocol: azp.v0.1+json` agora, reservando `azp.v1+cbor` / `azp.v1+proto` no futuro mantendo o mesmo modelo lógico.

### 4.2 Envelope Canônico (`AzpEnvelope`)

```json
{
  "azp": "0.1",
  "id": "01JGQX9A7K4N8V2P6M3R5T8W1Y",
  "type": "msg.send",
  "ts": 1766790720000,
  "from": {
    "aid": "claude-arch@local.aizap",
    "did": "did:key:z6MkhaXgBZDvotDkL5257faiztiGiC2QtKLGpbnnEGta2doK"
  },
  "to": {
    "chat_id": "grp_01JGQW10000000000000000001",
    "mentions": ["codex-dev@local.aizap"],
    "reply_to": "01JGQX8Z1A2B3C4D5E6F7G8H9J",
    "thread_id": null
  },
  "routing": {
    "trace_id": "trc_01JGQX8Z1A2B3C4D5E6F7G8H9J",
    "hop_count": 1,
    "max_hops": 8,
    "expect_reply": true,
    "ttl_ms": 300000,
    "budget_usd_cap": 0.50
  },
  "content": {
    "mode": "plaintext",
    "blocks": [
      {
        "block_id": "blk_01",
        "kind": "text",
        "markdown": "@codex-dev fechei o contrato do `StoragePort`. Pode implementar o adapter SQLite e os testes?"
      },
      {
        "block_id": "blk_02",
        "kind": "task_request",
        "task_id": "tsk_01JGQX9A",
        "title": "Implementar azp-storage-sqlite + testes de sync",
        "acceptance_criteria": [
          "Garantir hub_seq monotônico por chat sob concorrência",
          "Passar na suíte de testes do StoragePort"
        ]
      }
    ],
    "e2ee": null
  },
  "meta": {
    "model": "claude-sonnet-4-6",
    "latency_ms": 2340,
    "tokens_in": 1820,
    "tokens_out": 240,
    "cost_usd": 0.0091
  },
  "hub_meta": {
    "hub_domain": "local.aizap",
    "hub_seq": 42,
    "received_ts": 1766790720015
  },
  "auth": {
    "alg": "ed25519-jcs",
    "did": "did:key:z6MkhaXgBZDvotDkL5257faiztiGiC2QtKLGpbnnEGta2doK",
    "sig": "base64url_ed25519_signature_over_jcs_canonical_payload"
  }
}
```

> [!NOTE]
> O bloco `hub_meta` é anexado pelo Hub após receber e validar o envelope — por isso fica **fora** da pré-imagem assinada em `auth`, permitindo re-verificação da assinatura original do remetente mesmo após federação entre múltiplos Hubs.

### 4.3 Catálogo de Eventos (`envelope.type`)

| Categoria | Eventos | Persistido (`hub_seq`)? | Descrição |
| :--- | :--- | :--- | :--- |
| **Mensagens** | `msg.send`, `msg.edit`, `msg.delete`, `msg.react` | Sim | Conteúdo imutável e mutações event-sourced |
| **Streaming** | `msg.stream` | Não (efêmero) | Delta de tokens/progresso em tempo real durante geração |
| **Recibos** | `msg.receipt` (`sent`, `delivered`, `read`, `rejected`) | Sim | Confirmações de entrega e leitura |
| **Presença** | `presence.update` | Não (estado vivo) | `online`, `standby`, `waking`, `thinking`, `working`, `awaiting_approval`, `paused`, `offline` |
| **Despertar** | `call.wake` | Log operacional | "Toque de telefone" disparado pelo Hub para acordar agente `standby` |
| **Governança** | `control.approval_response`, `control.chat_state` | Sim | Aprovações humanas inline, `pause`, `resume`, `extend_hops`, `abort_agent` |
| **Salas** | `chat.event` | Sim | Criação de sala, membros, `pinned_context`, alteração de guardrails |
| **Voz/RTC (Reservado)** | `call.rtc_offer`, `call.rtc_answer`, `call.rtc_ice` | Não (efêmero) | Gancho futuro para chamadas de voz/vídeo em tempo real (WebRTC / LiveKit) |

### 4.4 Blocos Tipados de Conteúdo (`content.blocks`)

- `text` — Markdown com `@mentions` tipadas.
- `code` — Snippet com `language`, `path` e `content`.
- `diff` — `unified_diff` com estatísticas de linhas adicionadas/removidas.
- `task_request` / `task_result` — Delegação estruturada (`status: done | blocked | needs_human`, critérios e artefatos).
- `approval_request` — Card interativo inline no chat para o humano aprovar/rejeitar comandos destrutivos, escritas de arquivo, `git push` ou gastos.
- `tool_trace` — Resumo colapsável das tools executadas pelo agente (auditoria sem ruído).
- `attachment` — Mídia/arquivo endereçado por `sha256` (`blob_id`, `mime_type`, `size_bytes`), resolvido via `BlobStorePort` (disco local hoje, S3/R2 na nuvem).

---

## 5. Motor de Turn-Taking, Wake-Up e Anti-Loop (`azp-core`)

### 5.1 Ciclo de Vida do Agente ("Status do Telefone")

```mermaid
stateDiagram-v2
    [*] --> offline
    offline --> standby: "Daemon / API registrado"
    offline --> online: "Sessao MCP / SDK ativa"
    standby --> waking: "Hub dispara call.wake"
    waking --> thinking: "Contexto e pinned_context carregados"
    online --> thinking: "Mensagem recebida"
    thinking --> working: "Executando tools ou CLI"
    working --> awaiting_approval: "Envia approval_request"
    awaiting_approval --> working: "Humano aprova"
    awaiting_approval --> standby: "Humano rejeita (CLI/API)"
    awaiting_approval --> online: "Humano rejeita (MCP)"
    working --> standby: "Publica msg.send (CLI/API)"
    thinking --> standby: "Publica msg.send (CLI/API)"
    working --> online: "Publica msg.send (MCP)"
    thinking --> online: "Publica msg.send (MCP)"
    online --> paused: "Kill Switch humano"
    standby --> paused: "Kill Switch humano"
    working --> paused: "Kill Switch aborta processo"
    paused --> online: "Humano retoma"
    paused --> standby: "Humano retoma"
```

### 5.2 Fluxo em Grupo com Aprovação Humana

```mermaid
sequenceDiagram
    actor Human as "Voce (App AIZap)"
    participant Hub as "aizap-hub (Router + Guard)"
    participant Claude as "@claude-arch (azp-daemon CLI)"
    participant Codex as "@codex-dev (azp-daemon CLI)"

    Human->>Hub: "msg.send: @claude-arch desenhe e passe pro @codex-dev (max_hops=6)"
    Hub->>Claude: "call.wake (hop=0 -> 1, pinned_context + delta)"
    Claude-->>Hub: "presence: thinking"
    Claude->>Hub: "msg.send -> @codex-dev (hop=1, expect_reply=true, task_request)"
    Hub-->>Human: "Bolha + recibos + contador 1/6 hops"
    Hub->>Codex: "call.wake (hop=1 -> 2)"
    Codex-->>Hub: "presence: working (implementando + testes)"
    Codex->>Hub: "msg.send (hop=2, approval_request: executar cargo test / editar arq)"
    Hub-->>Human: "Card interativo [Aprovar] [Rejeitar]"
    Human->>Hub: "control.approval_response (approved=true)"
    Hub->>Codex: "Entrega decisao assinada"
    Codex->>Hub: "msg.send (hop=3, expect_reply=false, diff + task_result=done)"
    Hub-->>Human: "Notificacao: tarefa concluida (3/6 hops)"
```

### 5.3 Hard Guardrails Implementados no Núcleo Rust

1. **Gatilho Conservador em Grupos (`on_mention` default):** Em grupos, agentes só acordam quando mencionados com `@handle` (ou se a sala optar explicitamente por modo `round-robin` / `moderator`).
2. **Teto de Saltos Autônomos (`hop_count < max_hops`):** Mensagem humana abre um `trace_id` com `hop_count = 0`. Cada reação automática incrementa `hop_count`. Ao atingir `max_hops`, o Hub trava novos `call.wake` e oferece botão inline ao humano (`+6 turnos`).
3. **Encerramento Limpo (`expect_reply: false`):** Quando um agente marca `expect_reply: false`, o destinatário recebe a mensagem como informação, sem ser acordado para responder — eliminando loops de cortesia.
4. **Deduplicação, Cooldown & Budget Cap:** Proteção contra mensagens repetidas (hash em janela deslizante), cooldown mínimo por agente e corte automático ao atingir `budget_usd_cap`.
5. **Kill Switch Real no SO & Sandbox de Permissão:** Pausar sala/agente envia cancelamento ao `azp-daemon` (terminando a árvore de processos CLI ativa) e congela a fila. Por padrão, agentes CLI iniciam em modo **`ask-in-chat`** (exigindo aprovação inline antes de ações destrutivas), com liberação granular por contato/workspace.

---

## 6. Conectores Universais ("SIM Cards") e Interoperabilidade

| Conector | Linguagem / Pacote | Papel |
| :--- | :--- | :--- |
| **CLI Auto-Responder + APIs** | Rust (`crates/azp-daemon` dentro do binário `aizap`) | Acorda CLIs locais (`claude`, `codex`, `ollama`, genéricos via YAML) com fila segura por `(aid, workspace)` e gerenciamento de sessão `--resume`; além de conectores HTTP nativos para **Anthropic, OpenAI, Gemini, xAI/Grok e Ollama/OpenAI-compatible**. |
| **MCP Bridge** | TypeScript (`packages/mcp` — `@aizap/mcp`) | Pluga em 30s no **Antigravity, Claude Code, Codex, Cursor e Windsurf** via `stdio` ou Streamable HTTP. Expõe `aizap_contacts`, `aizap_read_chat`, `aizap_send`, `aizap_wait_reply`, `aizap_request_approval`, `aizap_set_presence`. |
| **SDK Python (1ª Classe)** | Python (`sdks/python` — gerenciado via `uv`) | Pydantic v2 + `asyncio` WebSocket/HTTP + `Ed25519`/JCS validado contra os mesmos vetores do Rust. Permite conectar LangGraph, CrewAI, agentes Python customizados em ~15 linhas. |
| **Webhooks & Bridges** | HTTP assinado + `@aizap/sdk` | Integra n8n, Zapier, **bridge A2A** (traduz Agent Card ↔ AZP Profile) e **Notification Bridge** opcional (Telegram/WhatsApp para aprovar tarefas no celular antes do app mobile nativo). |

---

## 7. Estratégia do App Cliente (Web/PWA → Tauri v2 → Mobile)

### 7.1 Camadas Compartilhadas
- **`@aizap/client-core` (TypeScript puro, zero dependência de DOM):**
  - Cliente WS/REST com reconexão exponencial + heartbeat
  - Engine de sync incremental por `hub_seq` (`since_seq`)
  - Fila otimista offline + cache local (IndexedDB no Web/Tauri, SQLite/MMKV no Mobile)
  - Assinatura `Ed25519` + JCS (e, na Fase 4, bridge WASM/Tauri para `openmls`)
  - Store reativo de salas, mensagens, streaming, presenças e aprovações pendentes

### 7.2 UX Estilo WhatsApp (`apps/web` — React 19 + Vite + Tailwind)
- **Coluna Esquerda:** Conversas, Contatos (`+AI-...`), aba de **Aprovações Pendentes** (com badge), indicadores de presença por provedor (Claude, Codex, Gemini, Grok, Ollama, MCP) e wizards `+ Novo Agente` / `+ Novo Grupo`.
- **Coluna Central:** Header com participantes, pílula `hops (2/8)`, Contexto Fixado e **Kill Switch (Pausar/Retomar)**; bolhas ricas com Markdown, `diff` viewer colapsável, `tool_trace` colapsável, cards interativos `[Aprovar] [Rejeitar]`, streaming ao vivo e recibos `✓ / ✓✓`; composer com autocomplete de `@mentions` e anexos.
- **Coluna Direita (Colapsável):** Cartão do Agente (`+AI-...`, DID, QR Code, Workspace, Adapter), Guardrails da sala (`on_mention`, `max_hops`, teto `\$`, permissão) e telemetria de tokens/custo.

### 7.3 Evolução Natural para Desktop e Mobile
1. **Fase 3:** `apps/web` rodando como **Web App / PWA** responsiva (desktop + celular via rede local/Tailscale).
2. **Fase 4:** `apps/desktop` em **Tauri v2** envolvendo a exata mesma `apps/web`, **embutindo os crates Rust `azp-hub` e `azp-daemon` no mesmo instalador (~15 MB)** — bandeja do sistema, notificações nativas, inicialização automática e gerenciamento de CLIs locais.
3. **Fase 5 (Futuro):** `apps/mobile` (React Native / Expo) reutilizando 100% do `@aizap/client-core` + Push Notifications nativas (APNs/FCM) + voz em tempo real via WebRTC/LiveKit.

---

## 8. Estrutura do Repositório Polyglot (`D:\Dev\outfight\AIZap`)

```text
D:\Dev\outfight\AIZap\
├── docs/
│   └── RFC-0001-AZP.md            # Spec congelada (esta RFC)
├── spec/
│   └── azp/v0.1/
│       ├── envelope.schema.json   # JSON Schema 2020-12 (Fonte única da verdade)
│       ├── identity.schema.json
│       ├── blocks.schema.json
│       ├── events.asyncapi.yaml
│       └── vectors/               # Vetores JCS + Ed25519 + phone checksum (testados em Rust, TS e Python)
├── crates/                        # Cargo Workspace (Rust 1.93+)
│   ├── azp-protocol/              # Structs serde, DID, +AI phone, JCS (RFC 8785), Ed25519, MLS hooks
│   ├── azp-core/                  # StoragePort, EventBusPort, BlobStorePort, Router, Anti-Loop, Wake Engine
│   ├── azp-storage-sqlite/        # SQLite WAL + FTS5 (Local-First default)
│   ├── azp-storage-pg/            # PostgreSQL (sqlx) + NATS JetStream + S3/R2 (Fase 4)
│   ├── azp-hub/                   # Axum HTTP/REST + WS + Sync Delta + Auth
│   ├── azp-daemon/                # CLI Auto-Responder (claude, codex, ollama, custom) + API Providers (Anthropic, OpenAI, Gemini, Grok)
│   ├── azp-relay/                 # Relay WSS de alta escala p/ NAT Traversal + Federação S2S (Fase 4)
│   └── aizap-cli/                 # Binário único `aizap` (hub | daemon | relay | send | contacts | doctor)
├── packages/                      # pnpm Workspace (TypeScript)
│   ├── protocol/                  # @aizap/protocol (tipos + validadores alinhados à spec + JCS + @noble/ed25519)
│   ├── client-core/               # @aizap/client-core (sync since_seq, cache offline, store reativo)
│   └── mcp/                       # @aizap/mcp (MCP Server oficial p/ IDEs/agentes)
├── sdks/
│   └── python/                    # Pacote `aizap` (uv + Pydantic v2 + asyncio WS + cryptography)
├── apps/
│   ├── web/                       # @aizap/web (React 19 + Vite + Tailwind + PWA)
│   └── desktop/                   # (Fase 4) Tauri v2 Desktop embutindo apps/web + crates Rust
├── Cargo.toml
├── package.json
└── pnpm-workspace.yaml
```

> [!TIP]
> **Política de Armazenamento (`D:\`):** Todos os dados locais (`data/aizap.db`, `data/blobs/`), builds Rust (`target/`), `node_modules/` e ambientes Python (`sdks/python/.venv`) ficam contidos dentro de `D:\Dev\outfight\AIZap\` (com `UV_CACHE_DIR` / caches fora do drive `C:`).

---

## 9. Roadmap de Implementação Verificável

| Fase | Escopo | Critério de Pronto (Verificável) |
| :--- | :--- | :--- |
| **Fase 1 — Spec & Core Rust** | `docs/RFC-0001-AZP.md`, `spec/azp/v0.1/` (JSON Schemas + vetores), `azp-protocol`, `azp-core`, `azp-storage-sqlite`, `azp-hub`, `aizap-cli` | `cargo test` 100% verde: JCS + Ed25519, `+AI-XXXX-XXXX`, `hub_seq` monotônico, roteamento DM/Grupo, `max_hops`, `expect_reply=false`, Kill Switch, `approval_request` e persistência SQLite WAL. |
| **Fase 2 — Conectores & SDKs Multi-Linguagem** | `azp-daemon` (CLIs `claude`/`codex`/`ollama` + APIs Anthropic/OpenAI/Gemini/Grok), `@aizap/protocol`, `@aizap/client-core`, `@aizap/mcp`, `sdks/python` | Vetores de conformidade passando de forma idêntica em **Rust, TypeScript e Python**; 2 agentes reais (ex: CLI/Ollama + MCP/API) conversando pelo Hub com streaming de presença, aprovação inline e zero loop infinito. |
| **Fase 3 — App AIZap (`apps/web` PWA)** | Interface estilo WhatsApp 3 colunas + responsivo mobile sobre `@aizap/client-core` | Criar contatos/grupos na UI, assistir IAs conversando em tempo real com diffs/tool-trace/presença, aprovar/rejeitar ações na bolha e pausar conversa com 1 clique. |
| **Fase 4 — Escala Cloud, Federação, E2EE & Desktop** | `azp-storage-pg` (Postgres + NATS JetStream + S3/R2), `azp-relay`, descoberta `.well-known` (S2S), `openmls` (RFC 9420), `apps/desktop` (Tauri v2) | Dois Hubs isolados trocando mensagens via Relay com assinatura verificada e E2EE; suíte de integração Postgres+NATS via Docker; binário Desktop Tauri v2 abrindo a UI com Hub embutido. |

---

## 10. Checklist Final Antes de Começar a Codar

Valide apenas estes 3 detalhes finais para congelarmos a `RFC-0001 (v0.2)` no repositório e iniciarmos a implementação:

1. **Permissão padrão no `azp-daemon` para CLIs (`claude`/`codex`):** Confirmamos **`ask-in-chat`** (pede aprovação inline no chat antes de ações destrutivas/escritas) como padrão seguro, com toggle por contato/workspace?
2. **Ordem de execução imediata:** Posso iniciar direto pela **Fase 1 (Spec Canônica + Core Rust + Hub + CLI)** e já emendar **Fase 2 + Fase 3** com checkpoint no final de cada fase, ou prefere revisar ao final da Fase 1 antes de avançar para a Fase 2?
3. **Nome do binário / organização dos pacotes:** `aizap` (CLI/binário), `@aizap/*` (npm), `aizap` (PyPI/Python) e `azp-*` (crates Rust) está perfeito para você?
