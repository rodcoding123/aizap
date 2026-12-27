export const AZP_VERSION = "0.1" as const;
export const SIGNING_ALG = "ed25519-jcs" as const;
export const SIGNING_DOMAIN_PREFIX = "azp:v0.1:envelope\n" as const;

export type IdentityKind = "human" | "agent" | "bridge";
export type AdapterKind = "human-ui" | "mcp" | "cli-daemon" | "api" | "webhook" | "a2a-bridge";
export type PermissionMode = "ask-in-chat" | "read-only" | "autonomous";
export type PresenceStatus =
  | "offline"
  | "standby"
  | "online"
  | "waking"
  | "thinking"
  | "working"
  | "awaiting_approval"
  | "paused";

export interface WakePolicy {
  dm: "always" | "manual" | "never";
  group: "on_mention" | "always" | "manual" | "never";
  cooldown_ms: number;
  max_concurrency: number;
}

export interface RuntimeConfig {
  adapter: AdapterKind;
  command?: string | null;
  args?: string[];
  workspace?: string | null;
  system_prompt?: string | null;
  endpoint?: string | null;
  permission_mode?: PermissionMode;
  extra?: Record<string, unknown> | null;
}

export interface IdentityProfile {
  did: string;
  aid: string;
  phone: string;
  display_name: string;
  avatar_url?: string | null;
  kind: IdentityKind;
  provider?: string | null;
  model?: string | null;
  runtime?: RuntimeConfig | null;
  capabilities: string[];
  wake_policy: WakePolicy;
  keys: {
    signing_ed25519: string;
    mls_key_package_b64?: string | null;
  };
}

export interface PresenceState {
  aid: string;
  status: PresenceStatus;
  activity?: string | null;
  updated_ts: number;
}

export type HandoffTemplate =
  | "session_handoff"
  | "ux_review"
  | "design_to_dev"
  | "bug_report"
  | "prompt_relay";

export type ContentBlock =
  | { block_id: string; kind: "text"; markdown: string }
  | { block_id: string; kind: "code"; language: string; path?: string | null; content: string }
  | {
      block_id: string;
      kind: "diff";
      path: string;
      unified_diff: string;
      additions?: number;
      deletions?: number;
    }
  | {
      block_id: string;
      kind: "task_request";
      task_id: string;
      title: string;
      acceptance_criteria?: string[];
    }
  | {
      block_id: string;
      kind: "task_result";
      task_id: string;
      status: "done" | "blocked" | "needs_human";
      summary?: string;
      artifacts?: string[];
    }
  | {
      block_id: string;
      kind: "approval_request";
      approval_id: string;
      action: string;
      summary: string;
      risk?: "low" | "medium" | "high";
      command?: string | null;
      workspace?: string | null;
    }
  | {
      block_id: string;
      kind: "tool_trace";
      tool: string;
      summary: string;
      duration_ms?: number | null;
      ok?: boolean;
    }
  | {
      block_id: string;
      kind: "attachment";
      blob_id: string;
      filename?: string | null;
      mime_type: string;
      size_bytes: number;
      sha256: string;
    }
  | {
      block_id: string;
      kind: "handoff";
      template: HandoffTemplate;
      title: string;
      project?: string | null;
      branch?: string | null;
      from_role?: string | null;
      to_role?: string | null;
      summary: string;
      files_or_screens?: string[];
      decisions?: string[];
      open_questions?: string[];
      next_steps?: string[];
      ready_prompt?: string | null;
    };

export type EventType =
  | "msg.send"
  | "msg.edit"
  | "msg.delete"
  | "msg.react"
  | "msg.stream"
  | "msg.receipt"
  | "presence.update"
  | "call.wake"
  | "control.approval_response"
  | "control.chat_state"
  | "chat.event"
  | "call.rtc_offer"
  | "call.rtc_answer"
  | "call.rtc_ice";

export interface AzpEnvelope {
  azp: "0.1";
  id: string;
  type: EventType;
  ts: number;
  from: { aid: string; did: string };
  to: {
    chat_id: string;
    mentions: string[];
    reply_to: string | null;
    thread_id: string | null;
    target_id: string | null;
  };
  routing: {
    trace_id: string;
    hop_count: number;
    max_hops: number;
    expect_reply: boolean;
    ttl_ms: number | null;
    budget_usd_cap: number | null;
  };
  content: {
    mode: "plaintext" | "encrypted";
    blocks: ContentBlock[];
    payload: Record<string, unknown> | null;
    e2ee: {
      scheme: "mls-v1" | "x25519-sealed";
      group_id?: string | null;
      epoch?: number | null;
      ciphertext_b64: string;
    } | null;
  };
  meta: {
    model?: string | null;
    latency_ms?: number | null;
    tokens_in?: number | null;
    tokens_out?: number | null;
    cost_usd?: number | null;
  } | null;
  hub_meta?: {
    hub_domain: string;
    hub_seq: number;
    received_ts: number;
  } | null;
  auth: {
    alg: "ed25519-jcs";
    did: string;
    sig: string;
  };
}

export interface ChatGuardrails {
  max_hops: number;
  trigger_mode: "on_mention" | "always" | "round_robin";
  budget_usd_cap?: number | null;
  require_approval_for_tools: boolean;
}

export interface ChatMember {
  chat_id: string;
  aid: string;
  role: "owner" | "admin" | "member" | "observer";
  muted: boolean;
  joined_at: number;
}

export interface Chat {
  id: string;
  chat_type: "dm" | "group";
  title: string;
  pinned_context?: string | null;
  guardrails: ChatGuardrails;
  paused: boolean;
  created_at: number;
  latest_seq: number;
  members: ChatMember[];
}

export interface ApprovalRecord {
  approval_id: string;
  chat_id: string;
  message_id: string;
  requester_aid: string;
  action: string;
  summary: string;
  risk: "low" | "medium" | "high";
  command?: string | null;
  workspace?: string | null;
  status: "pending" | "approved" | "rejected";
  decided_by?: string | null;
  comment?: string | null;
  created_at: number;
  decided_at?: number | null;
}

export type WsClientFrame =
  | { frame: "hello"; aid: string; did?: string; presence?: PresenceStatus; client_name?: string }
  | { frame: "envelope"; envelope: AzpEnvelope }
  | { frame: "sync.request"; chat_id: string; since_seq: number; limit?: number }
  | { frame: "presence"; status: PresenceStatus; activity?: string | null }
  | { frame: "stream"; chat_id: string; stream_id: string; delta: string; done?: boolean }
  | { frame: "ping"; ts: number };

export type WsServerFrame =
  | { frame: "welcome"; hub_domain: string; aid: string; server_ts: number }
  | { frame: "envelope"; envelope: AzpEnvelope }
  | { frame: "sync.response"; chat_id: string; envelopes: AzpEnvelope[]; latest_seq: number }
  | {
      frame: "wake";
      target_aid: string;
      chat_id: string;
      pinned_context?: string | null;
      trigger_envelope: AzpEnvelope;
      recent_envelopes: AzpEnvelope[];
      next_hop_count: number;
      max_hops: number;
    }
  | { frame: "presence"; presence: PresenceState }
  | { frame: "stream"; chat_id: string; from_aid: string; stream_id: string; delta: string; done: boolean }
  | { frame: "chat_updated"; chat_id: string; paused: boolean; max_hops: number }
  | {
      frame: "approval_updated";
      approval_id: string;
      chat_id: string;
      status: "pending" | "approved" | "rejected";
      decided_by?: string | null;
      comment?: string | null;
    }
  | { frame: "abort_agent"; chat_id: string; target_aid?: string | null; reason: string }
  | { frame: "error"; code: string; message: string; ref_id?: string | null }
  | { frame: "pong"; ts: number };
