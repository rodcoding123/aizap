import type {
  ApprovalRecord,
  AzpEnvelope,
  Chat,
  ChatGuardrails,
  ContentBlock,
  HandoffTemplate,
  IdentityKind,
  IdentityProfile,
  PresenceState,
  PresenceStatus,
  RuntimeConfig,
  WakePolicy,
  WsClientFrame,
  WsServerFrame,
} from "@aizap/protocol";

export type ConnectionState = "disconnected" | "connecting" | "connected";

export interface WebSocketLike {
  readyState: number;
  send(data: string): void;
  close(): void;
  addEventListener?(type: string, listener: (ev: { data?: unknown }) => void): void;
  on?(type: string, listener: (...args: unknown[]) => void): void;
}

export interface AizapClientOptions {
  hubUrl: string;
  aid?: string;
  authToken?: string | null;
  clientName?: string;
  presence?: PresenceStatus;
  webSocketFactory?: (url: string, protocols?: string[]) => WebSocketLike;
}

export class AizapClient {
  readonly hubHttp: string;
  readonly hubWs: string;
  private readonly aid?: string;
  private authToken: string | null;
  private readonly clientName: string;
  private readonly initialPresence: PresenceStatus;
  private readonly wsFactory: (url: string, protocols?: string[]) => WebSocketLike;
  private ws: WebSocketLike | null = null;
  private reconnectTimer: ReturnType<typeof setTimeout> | null = null;
  private stopped = false;
  private state: ConnectionState = "disconnected";
  private readonly frameListeners = new Set<(frame: WsServerFrame) => void>();
  private readonly stateListeners = new Set<(state: ConnectionState) => void>();

  constructor(opts: AizapClientOptions) {
    this.hubHttp = opts.hubUrl.replace(/\/+$/, "");
    this.hubWs = this.hubHttp.replace(/^http/i, "ws") + "/azp/v1/ws";
    this.aid = opts.aid;
    this.authToken = opts.authToken ?? null;
    this.clientName = opts.clientName ?? "@aizap/client-core";
    this.initialPresence = opts.presence ?? "online";
    this.wsFactory =
      opts.webSocketFactory ??
      ((url, protocols) => new WebSocket(url, protocols) as unknown as WebSocketLike);
  }

  setAuthToken(token: string | null) {
    this.authToken = token && token.trim() ? token.trim() : null;
  }

  getAuthToken(): string | null {
    return this.authToken;
  }

  blobUrl(blobId: string): string {
    const base = `${this.hubHttp}/azp/v1/blobs/${encodeURIComponent(blobId)}`;
    return this.authToken ? `${base}?token=${encodeURIComponent(this.authToken)}` : base;
  }

  get connectionState(): ConnectionState {
    return this.state;
  }

  onFrame(listener: (frame: WsServerFrame) => void): () => void {
    this.frameListeners.add(listener);
    return () => this.frameListeners.delete(listener);
  }

  onConnectionState(listener: (state: ConnectionState) => void): () => void {
    this.stateListeners.add(listener);
    return () => this.stateListeners.delete(listener);
  }

  private setState(next: ConnectionState) {
    this.state = next;
    for (const cb of this.stateListeners) cb(next);
  }

  connect(): void {
    this.stopped = false;
    if (this.ws && this.state !== "disconnected") return;
    this.setState("connecting");
    const wsTarget = this.authToken
      ? `${this.hubWs}?token=${encodeURIComponent(this.authToken)}`
      : this.hubWs;
    const socket = this.wsFactory(wsTarget, ["azp.v0.1+json"]);
    this.ws = socket;

    const handleOpen = () => {
      this.setState("connected");
      if (this.aid) {
        this.sendFrame({
          frame: "hello",
          aid: this.aid,
          presence: this.initialPresence,
          client_name: this.clientName,
        });
      }
    };

    const handleMessage = (raw: unknown) => {
      try {
        const text = typeof raw === "string" ? raw : String(raw);
        const frame = JSON.parse(text) as WsServerFrame;
        for (const cb of this.frameListeners) cb(frame);
      } catch {
        // ignore malformed frames
      }
    };

    const handleClose = () => {
      this.ws = null;
      this.setState("disconnected");
      if (!this.stopped) {
        this.reconnectTimer = setTimeout(() => this.connect(), 2000);
      }
    };

    if (typeof socket.addEventListener === "function") {
      socket.addEventListener("open", handleOpen);
      socket.addEventListener("message", (ev) => handleMessage(ev.data));
      socket.addEventListener("close", handleClose);
      socket.addEventListener("error", () => {});
    } else if (typeof socket.on === "function") {
      socket.on("open", handleOpen);
      socket.on("message", (data) => handleMessage(data));
      socket.on("close", handleClose);
      socket.on("error", () => {});
    }
  }

  disconnect(): void {
    this.stopped = true;
    if (this.reconnectTimer) clearTimeout(this.reconnectTimer);
    this.ws?.close();
    this.ws = null;
    this.setState("disconnected");
  }

  sendFrame(frame: WsClientFrame): void {
    if (this.ws && this.ws.readyState === 1) {
      this.ws.send(JSON.stringify(frame));
    }
  }

  private async request<T>(path: string, init?: RequestInit): Promise<T> {
    const authHeader: Record<string, string> = this.authToken
      ? { authorization: `Bearer ${this.authToken}` }
      : {};
    const res = await fetch(`${this.hubHttp}${path}`, {
      ...init,
      headers: {
        "content-type": "application/json",
        ...authHeader,
        ...(init?.headers ?? {}),
      },
    });
    if (!res.ok) {
      const errText = await res.text();
      throw new Error(`Hub HTTP ${res.status}: ${errText}`);
    }
    return (await res.json()) as T;
  }

  health() {
    return this.request<{
      ok: boolean;
      azp: string;
      hub_domain: string;
      hub_did: string;
      auth_required?: boolean;
    }>("/health");
  }

  listIdentities() {
    return this.request<{ identities: IdentityProfile[]; presences: PresenceState[] }>(
      "/azp/v1/identities",
    );
  }

  createIdentity(req: {
    handle?: string;
    aid?: string;
    display_name: string;
    kind: IdentityKind;
    provider?: string;
    model?: string;
    runtime?: RuntimeConfig;
    capabilities?: string[];
    wake_policy?: Partial<WakePolicy>;
    did?: string;
    signing_ed25519?: string;
  }) {
    return this.request<{ identity: IdentityProfile; contact_uri: string; seed_b64?: string }>(
      "/azp/v1/identities",
      { method: "POST", body: JSON.stringify(req) },
    );
  }

  deleteIdentity(aid: string) {
    return this.request<{ deleted: boolean }>(`/azp/v1/identities/${encodeURIComponent(aid)}`, {
      method: "DELETE",
    });
  }

  listChats() {
    return this.request<{ chats: Chat[] }>("/azp/v1/chats");
  }

  createChat(req: {
    chat_type: "dm" | "group";
    title: string;
    members: string[];
    pinned_context?: string;
    guardrails?: Partial<ChatGuardrails>;
  }) {
    return this.request<{ chat: Chat }>("/azp/v1/chats", {
      method: "POST",
      body: JSON.stringify(req),
    });
  }

  patchChat(
    chatId: string,
    req: {
      title?: string;
      pinned_context?: string | null;
      guardrails?: ChatGuardrails;
      paused?: boolean;
    },
  ) {
    return this.request<{ chat: Chat }>(`/azp/v1/chats/${encodeURIComponent(chatId)}`, {
      method: "PATCH",
      body: JSON.stringify(req),
    });
  }

  syncChat(chatId: string, sinceSeq = 0, limit = 100) {
    return this.request<{
      chat_id: string;
      since_seq: number;
      latest_seq: number;
      envelopes: AzpEnvelope[];
    }>(`/azp/v1/chats/${encodeURIComponent(chatId)}/sync?since_seq=${sinceSeq}&limit=${limit}`);
  }

  ingestEnvelope(envelope: AzpEnvelope) {
    return this.request<{
      envelope: AzpEnvelope;
      hub_seq: number;
      duplicate: boolean;
      blocked_reasons: string[];
    }>("/azp/v1/envelopes", {
      method: "POST",
      body: JSON.stringify(envelope),
    });
  }

  sendManagedMessage(
    chatId: string,
    req: {
      from_aid: string;
      text?: string;
      blocks?: ContentBlock[];
      mentions?: string[];
      reply_to?: string;
      max_hops?: number;
      expect_reply?: boolean;
    },
  ) {
    return this.request<{ envelope: AzpEnvelope; hub_seq: number; blocked_reasons: string[] }>(
      `/azp/v1/chats/${encodeURIComponent(chatId)}/messages`,
      { method: "POST", body: JSON.stringify(req) },
    );
  }

  chatControl(
    chatId: string,
    req: {
      from_aid: string;
      action: "pause" | "resume" | "extend_hops" | "abort_agent";
      delta?: number;
      target_aid?: string;
    },
  ) {
    return this.request(`/azp/v1/chats/${encodeURIComponent(chatId)}/control`, {
      method: "POST",
      body: JSON.stringify(req),
    });
  }

  listApprovals(params?: { chat_id?: string; status?: "pending" | "approved" | "rejected" }) {
    const qs = new URLSearchParams();
    if (params?.chat_id) qs.set("chat_id", params.chat_id);
    if (params?.status) qs.set("status", params.status);
    const suffix = qs.toString() ? `?${qs.toString()}` : "";
    return this.request<{ approvals: ApprovalRecord[] }>(`/azp/v1/approvals${suffix}`);
  }

  decideApproval(approvalId: string, req: { from_aid: string; approved: boolean; comment?: string }) {
    return this.request(`/azp/v1/approvals/${encodeURIComponent(approvalId)}/decide`, {
      method: "POST",
      body: JSON.stringify(req),
    });
  }

  searchMessages(query: string, limit = 30) {
    return this.request<{ results: AzpEnvelope[] }>(
      `/azp/v1/search?q=${encodeURIComponent(query)}&limit=${limit}`,
    );
  }

  federationStatus() {
    return this.request<{
      hub_domain: string;
      hub_did: string;
      relay_url: string | null;
      relay_connected: boolean;
      e2ee_supported: string[];
    }>("/azp/v1/federation/status");
  }

  importContactUri(uri: string, displayName?: string) {
    return this.request<{ identity: IdentityProfile; contact_uri: string }>(
      "/azp/v1/contacts/import",
      {
        method: "POST",
        body: JSON.stringify({ uri, display_name: displayName }),
      },
    );
  }

  uploadBlob(req: { filename?: string; mime_type: string; data_b64: string }) {
    return this.request<{
      blob: {
        blob_id: string;
        sha256: string;
        filename?: string | null;
        mime_type: string;
        size_bytes: number;
      };
    }>("/azp/v1/blobs", {
      method: "POST",
      body: JSON.stringify(req),
    });
  }

  transcribeAudio(req: { audio_b64: string; mime_type?: string; language?: string }) {
    return this.request<{ transcript: string | null; engine: string; message?: string }>(
      "/azp/v1/audio/transcribe",
      {
        method: "POST",
        body: JSON.stringify(req),
      },
    );
  }

  listTemplates() {
    return this.request<{
      templates: Array<{
        id: HandoffTemplate;
        name: string;
        default_from_role: string;
        default_to_role: string;
        description: string;
      }>;
    }>("/azp/v1/templates");
  }

  quickSend(req: {
    from_aid: string;
    to: string;
    text?: string;
    blocks?: ContentBlock[];
    handoff?: {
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
    expect_reply?: boolean;
    max_hops?: number;
  }) {
    return this.request<{
      ok: boolean;
      status: "sent" | "ambiguous" | "not_found";
      resolved?: { kind: string; display_name: string; aid?: string; phone?: string; chat_id?: string };
      chat_id?: string;
      created_dm?: boolean;
      hub_seq?: number;
      envelope_id?: string;
      candidates?: Array<{ display_name: string; aid?: string; phone?: string }>;
    }>("/azp/v1/quick-send", {
      method: "POST",
      body: JSON.stringify(req),
    });
  }
}
