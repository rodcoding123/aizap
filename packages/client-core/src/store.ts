import type {
  ApprovalRecord,
  AzpEnvelope,
  Chat,
  IdentityProfile,
  PresenceState,
  WsServerFrame,
} from "@aizap/protocol";
import { AizapClient, ConnectionState } from "./client.js";

export interface StreamOverlay {
  streamId: string;
  fromAid: string;
  text: string;
}

export interface StoreSnapshot {
  connectionState: ConnectionState;
  identities: IdentityProfile[];
  presences: Record<string, PresenceState>;
  chats: Chat[];
  messagesByChat: Record<string, AzpEnvelope[]>;
  latestSeqByChat: Record<string, number>;
  approvals: ApprovalRecord[];
  streamsByChat: Record<string, StreamOverlay[]>;
}

/**
 * Platform-agnostic reactive state engine for Web/PWA, Tauri Desktop, and React Native.
 * Compatible directly with React `useSyncExternalStore`.
 */
export class AizapStore {
  private snapshot: StoreSnapshot = {
    connectionState: "disconnected",
    identities: [],
    presences: {},
    chats: [],
    messagesByChat: {},
    latestSeqByChat: {},
    approvals: [],
    streamsByChat: {},
  };

  private readonly listeners = new Set<() => void>();
  private unsubs: Array<() => void> = [];

  constructor(readonly client: AizapClient) {}

  getSnapshot = (): StoreSnapshot => this.snapshot;

  subscribe = (listener: () => void): (() => void) => {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  };

  private emit(next: Partial<StoreSnapshot>) {
    this.snapshot = { ...this.snapshot, ...next };
    for (const cb of this.listeners) cb();
  }

  async start(): Promise<void> {
    this.unsubs.forEach((u) => u());
    this.unsubs = [
      this.client.onConnectionState((connectionState) => this.emit({ connectionState })),
      this.client.onFrame((frame) => this.handleFrame(frame)),
    ];
    await this.refreshAll();
    this.client.connect();
  }

  stop(): void {
    this.unsubs.forEach((u) => u());
    this.unsubs = [];
    this.client.disconnect();
  }

  async refreshAll(): Promise<void> {
    const [idRes, chatRes, aprRes] = await Promise.all([
      this.client.listIdentities(),
      this.client.listChats(),
      this.client.listApprovals(),
    ]);
    const presences: Record<string, PresenceState> = {};
    for (const p of idRes.presences) presences[p.aid] = p;
    this.emit({
      identities: idRes.identities,
      presences,
      chats: chatRes.chats,
      approvals: aprRes.approvals,
    });
  }

  async syncChat(chatId: string): Promise<void> {
    const since = this.snapshot.latestSeqByChat[chatId] ?? 0;
    const res = await this.client.syncChat(chatId, since, 200);
    this.mergeEnvelopes(chatId, res.envelopes, res.latest_seq);
  }

  private mergeEnvelopes(chatId: string, incoming: AzpEnvelope[], latestSeq?: number) {
    const existing = this.snapshot.messagesByChat[chatId] ?? [];
    const byId = new Map<string, AzpEnvelope>(existing.map((e) => [e.id, e]));
    let maxSeq = latestSeq ?? this.snapshot.latestSeqByChat[chatId] ?? 0;

    for (const env of incoming) {
      byId.set(env.id, env);
      const seq = env.hub_meta?.hub_seq ?? 0;
      if (seq > maxSeq) maxSeq = seq;
    }

    const sorted = Array.from(byId.values()).sort(
      (a, b) => (a.hub_meta?.hub_seq ?? a.ts) - (b.hub_meta?.hub_seq ?? b.ts),
    );

    this.emit({
      messagesByChat: { ...this.snapshot.messagesByChat, [chatId]: sorted },
      latestSeqByChat: { ...this.snapshot.latestSeqByChat, [chatId]: maxSeq },
      chats: this.snapshot.chats.map((c) =>
        c.id === chatId ? { ...c, latest_seq: Math.max(c.latest_seq, maxSeq) } : c,
      ),
    });
  }

  private handleFrame(frame: WsServerFrame) {
    switch (frame.frame) {
      case "envelope":
        this.mergeEnvelopes(frame.envelope.to.chat_id, [frame.envelope]);
        break;
      case "sync.response":
        this.mergeEnvelopes(frame.chat_id, frame.envelopes, frame.latest_seq);
        break;
      case "presence":
        this.emit({
          presences: { ...this.snapshot.presences, [frame.presence.aid]: frame.presence },
        });
        break;
      case "stream": {
        const cur = this.snapshot.streamsByChat[frame.chat_id] ?? [];
        let next: StreamOverlay[];
        if (frame.done) {
          next = cur.filter((s) => s.streamId !== frame.stream_id);
        } else {
          const exists = cur.find((s) => s.streamId === frame.stream_id);
          next = exists
            ? cur.map((s) =>
                s.streamId === frame.stream_id ? { ...s, text: s.text + frame.delta } : s,
              )
            : [...cur, { streamId: frame.stream_id, fromAid: frame.from_aid, text: frame.delta }];
        }
        this.emit({
          streamsByChat: { ...this.snapshot.streamsByChat, [frame.chat_id]: next },
        });
        break;
      }
      case "chat_updated":
        this.emit({
          chats: this.snapshot.chats.map((c) =>
            c.id === frame.chat_id
              ? { ...c, paused: frame.paused, guardrails: { ...c.guardrails, max_hops: frame.max_hops } }
              : c,
          ),
        });
        break;
      case "approval_updated":
        void this.client.listApprovals().then((r) => this.emit({ approvals: r.approvals }));
        break;
      default:
        break;
    }
  }
}
