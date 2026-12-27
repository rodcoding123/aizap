import { useEffect, useMemo, useRef, useState, useSyncExternalStore } from "react";
import { AizapClient, AizapStore } from "@aizap/client-core";
import type { ApprovalRecord, IdentityProfile } from "@aizap/protocol";
import {
  Bot,
  Globe,
  Hash,
  MessageSquare,
  Pause,
  Phone,
  Play,
  Plus,
  Search,
  Send,
  ShieldAlert,
  Sliders,
  Sparkles,
  Users,
  Wifi,
  WifiOff,
} from "lucide-react";
import { InspectorPanel } from "./components/InspectorPanel";
import { MessageBubble } from "./components/MessageBubble";
import { NewAgentModal, NewGroupModal } from "./components/Modals";
import { ProviderAvatar, presenceColor } from "./components/ProviderAvatar";
import { FederationStatusInfo, QrContactModal } from "./components/QrContactModal";

const DEFAULT_HUB_URL = (() => {
  if (import.meta.env.VITE_AIZAP_HUB_URL) return import.meta.env.VITE_AIZAP_HUB_URL;
  if (typeof window === "undefined") return "http://127.0.0.1:4242";
  if (
    window.location.protocol === "tauri:" ||
    window.location.hostname === "tauri.localhost" ||
    window.location.port === "5173"
  ) {
    return "http://127.0.0.1:4242";
  }
  return window.location.origin;
})();

const SELF_AID = "you@local.aizap";

type SidebarTab = "chats" | "contacts" | "approvals";

export function App() {
  const storeRef = useRef<AizapStore | null>(null);
  if (!storeRef.current) {
    const client = new AizapClient({
      hubUrl: DEFAULT_HUB_URL,
      aid: SELF_AID,
      clientName: "@aizap/web",
      presence: "online",
    });
    storeRef.current = new AizapStore(client);
  }
  const store = storeRef.current;
  const snap = useSyncExternalStore(store.subscribe, store.getSnapshot);

  const [tab, setTab] = useState<SidebarTab>("chats");
  const [selectedChatId, setSelectedChatId] = useState<string | null>(null);
  const [search, setSearch] = useState("");
  const [draft, setDraft] = useState("");
  const [expectReply, setExpectReply] = useState(true);
  const [showInspector, setShowInspector] = useState(
    () => (typeof window !== "undefined" ? window.innerWidth >= 1280 : true),
  );
  const [showNewAgent, setShowNewAgent] = useState(false);
  const [showNewGroup, setShowNewGroup] = useState(false);
  const [qrModal, setQrModal] = useState<{ open: boolean; mode: "card" | "import"; contact: IdentityProfile | null }>({
    open: false,
    mode: "card",
    contact: null,
  });
  const [federation, setFederation] = useState<FederationStatusInfo | null>(null);
  const [sending, setSending] = useState(false);
  const [hubError, setHubError] = useState<string | null>(null);
  const feedBottomRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    store
      .start()
      .then(async () => {
        setHubError(null);
        try {
          setFederation(await store.client.federationStatus());
        } catch {
          // ignore if older hub
        }
      })
      .catch((err) => setHubError(err instanceof Error ? err.message : String(err)));
    return () => store.stop();
  }, [store]);

  useEffect(() => {
    if (!selectedChatId && snap.chats.length > 0) {
      setSelectedChatId(snap.chats[0].id);
    }
  }, [snap.chats, selectedChatId]);

  useEffect(() => {
    if (selectedChatId) {
      void store.syncChat(selectedChatId);
    }
  }, [selectedChatId, store]);

  const activeChat = useMemo(
    () => snap.chats.find((c) => c.id === selectedChatId) ?? null,
    [snap.chats, selectedChatId],
  );

  const activeMessages = useMemo(
    () => (selectedChatId ? snap.messagesByChat[selectedChatId] ?? [] : []),
    [snap.messagesByChat, selectedChatId],
  );

  const activeStreams = useMemo(
    () => (selectedChatId ? snap.streamsByChat[selectedChatId] ?? [] : []),
    [snap.streamsByChat, selectedChatId],
  );

  useEffect(() => {
    feedBottomRef.current?.scrollIntoView({ behavior: "smooth" });
  }, [activeMessages.length, activeStreams.length]);

  const identitiesByAid = useMemo(() => {
    const map: Record<string, IdentityProfile> = {};
    for (const id of snap.identities) map[id.aid] = id;
    return map;
  }, [snap.identities]);

  const approvalsById = useMemo(() => {
    const map: Record<string, ApprovalRecord> = {};
    for (const a of snap.approvals) map[a.approval_id] = a;
    return map;
  }, [snap.approvals]);

  const pendingApprovals = useMemo(
    () => snap.approvals.filter((a) => a.status === "pending"),
    [snap.approvals],
  );

  const lastHopCount = useMemo(() => {
    for (let i = activeMessages.length - 1; i >= 0; i--) {
      if (activeMessages[i].type === "msg.send") {
        return activeMessages[i].routing.hop_count;
      }
    }
    return 0;
  }, [activeMessages]);

  const filteredChats = useMemo(() => {
    const q = search.trim().toLowerCase();
    if (!q) return snap.chats;
    return snap.chats.filter(
      (c) =>
        c.title.toLowerCase().includes(q) ||
        c.members.some((m) => m.aid.toLowerCase().includes(q)),
    );
  }, [snap.chats, search]);

  const filteredContacts = useMemo(() => {
    const q = search.trim().toLowerCase();
    const list = snap.identities.filter((i) => i.aid !== SELF_AID);
    if (!q) return list;
    return list.filter(
      (i) =>
        i.display_name.toLowerCase().includes(q) ||
        i.aid.toLowerCase().includes(q) ||
        i.phone.toLowerCase().includes(q),
    );
  }, [snap.identities, search]);

  const openOrCreateDm = async (contact: IdentityProfile) => {
    const existing = snap.chats.find(
      (c) =>
        c.chat_type === "dm" &&
        c.members.length === 2 &&
        c.members.some((m) => m.aid === contact.aid) &&
        c.members.some((m) => m.aid === SELF_AID),
    );
    if (existing) {
      setSelectedChatId(existing.id);
      setTab("chats");
      return;
    }
    const { chat } = await store.client.createChat({
      chat_type: "dm",
      title: contact.display_name,
      members: [SELF_AID, contact.aid],
    });
    await store.refreshAll();
    setSelectedChatId(chat.id);
    setTab("chats");
  };

  const handleSend = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!activeChat || !draft.trim() || sending) return;
    setSending(true);
    try {
      await store.client.sendManagedMessage(activeChat.id, {
        from_aid: SELF_AID,
        text: draft.trim(),
        max_hops: activeChat.guardrails.max_hops,
        expect_reply: expectReply,
      });
      setDraft("");
      await store.syncChat(activeChat.id);
    } finally {
      setSending(false);
    }
  };

  const handleDecideApproval = async (approvalId: string, approved: boolean) => {
    await store.client.decideApproval(approvalId, {
      from_aid: SELF_AID,
      approved,
    });
    await store.refreshAll();
    if (activeChat) await store.syncChat(activeChat.id);
  };

  const agentMembersInActive = useMemo(() => {
    if (!activeChat) return [];
    return activeChat.members
      .map((m) => identitiesByAid[m.aid])
      .filter((p): p is IdentityProfile => Boolean(p && p.kind === "agent"));
  }, [activeChat, identitiesByAid]);

  return (
    <div className="flex h-screen w-screen overflow-hidden bg-[#0b1115] text-[#e8eff4]">
      {/* LEFT SWITCHBOARD SIDEBAR */}
      <aside className="flex h-full w-72 shrink-0 flex-col border-r border-white/8 bg-[#0b1115]">
        {/* Brand & Quick Actions */}
        <header className="flex h-14 items-center justify-between border-b border-white/8 px-4">
          <div className="flex items-center gap-2.5">
            <div className="flex h-8 w-8 items-center justify-center rounded-lg border border-emerald-400/35 bg-emerald-500/15 text-emerald-300">
              <Phone className="h-4 w-4" />
            </div>
            <div>
              <div className="flex items-center gap-1.5 text-sm font-semibold tracking-tight">
                AIZap
                <span className="font-mono-tabular rounded bg-white/6 px-1.5 py-0.5 text-[10px] font-normal text-[#9bb0bf]">
                  AZP 0.1
                </span>
              </div>
              <div className="font-mono-tabular flex items-center gap-1 text-[10px] text-[#687f90]">
                {snap.connectionState === "connected" ? (
                  <>
                    <Wifi className="h-2.5 w-2.5 text-emerald-400" />
                    <span className="text-emerald-400/90">Hub Conectado</span>
                  </>
                ) : (
                  <>
                    <WifiOff className="h-2.5 w-2.5 text-amber-400" />
                    <span>{snap.connectionState}</span>
                  </>
                )}
              </div>
            </div>
          </div>

          <div className="flex items-center gap-1">
            <button
              type="button"
              title="Federação / QR Code / Importar Contato Remoto"
              onClick={() =>
                setQrModal({
                  open: true,
                  mode: "card",
                  contact: identitiesByAid[SELF_AID] ?? snap.identities[0] ?? null,
                })
              }
              className="rounded-lg border border-white/8 p-1.5 text-[#9bb0bf] hover:border-emerald-400/40 hover:text-emerald-300"
            >
              <Globe className="h-4 w-4" />
            </button>
            <button
              type="button"
              title="Novo Agente (+AI)"
              onClick={() => setShowNewAgent(true)}
              className="rounded-lg border border-white/8 p-1.5 text-[#9bb0bf] hover:border-emerald-400/40 hover:text-emerald-300"
            >
              <Bot className="h-4 w-4" />
            </button>
            <button
              type="button"
              title="Novo Grupo / War Room"
              onClick={() => setShowNewGroup(true)}
              className="rounded-lg border border-white/8 p-1.5 text-[#9bb0bf] hover:border-sky-400/40 hover:text-sky-300"
            >
              <Plus className="h-4 w-4" />
            </button>
          </div>
        </header>

        {/* Search Well (inset darker) */}
        <div className="p-3">
          <div className="flex items-center gap-2 rounded-lg border border-white/8 bg-[#080d11] px-2.5 py-1.5 focus-within:border-emerald-400/45">
            <Search className="h-3.5 w-3.5 text-[#687f90]" />
            <input
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder="Buscar sala, @agente ou +AI..."
              className="w-full bg-transparent text-xs text-[#e8eff4] placeholder-[#465a69] focus:outline-none"
            />
          </div>
        </div>

        {/* Navigation Tabs */}
        <nav className="grid grid-cols-3 gap-1 border-b border-white/8 px-3 pb-2.5 text-[11px]">
          {[
            { id: "chats" as SidebarTab, label: "Conversas", icon: MessageSquare, count: snap.chats.length },
            {
              id: "contacts" as SidebarTab,
              label: "Contatos",
              icon: Phone,
              count: snap.identities.filter((i) => i.aid !== SELF_AID).length,
            },
            {
              id: "approvals" as SidebarTab,
              label: "Aprovar",
              icon: ShieldAlert,
              count: pendingApprovals.length,
              alert: pendingApprovals.length > 0,
            },
          ].map((item) => {
            const Icon = item.icon;
            const active = tab === item.id;
            return (
              <button
                key={item.id}
                type="button"
                onClick={() => setTab(item.id)}
                className={`flex items-center justify-center gap-1 rounded-lg px-2 py-1.5 font-medium transition ${
                  active
                    ? "bg-[#15212b] text-[#e8eff4]"
                    : "text-[#687f90] hover:bg-white/4 hover:text-[#9bb0bf]"
                }`}
              >
                <Icon className={`h-3.5 w-3.5 ${item.alert ? "text-amber-400" : ""}`} />
                <span>{item.label}</span>
                {item.count > 0 && (
                  <span
                    className={`font-mono-tabular rounded-full px-1.5 text-[10px] ${
                      item.alert
                        ? "bg-amber-500/25 text-amber-300"
                        : "bg-white/8 text-[#9bb0bf]"
                    }`}
                  >
                    {item.count}
                  </span>
                )}
              </button>
            );
          })}
        </nav>

        {hubError && (
          <div className="mx-3 mt-2 rounded-lg border border-rose-500/30 bg-rose-500/10 p-2.5 text-[11px] text-rose-200">
            Hub offline em <code className="font-mono-tabular">{DEFAULT_HUB_URL}</code>. Rode{" "}
            <code className="font-mono-tabular">aizap hub</code>.
          </div>
        )}

        {/* Sidebar List Body */}
        <div className="flex-1 overflow-y-auto p-2">
          {tab === "chats" && (
            <div className="space-y-1">
              {filteredChats.map((chat) => {
                const selected = chat.id === selectedChatId;
                const otherAid = chat.members.find((m) => m.aid !== SELF_AID)?.aid;
                const otherProfile = otherAid ? identitiesByAid[otherAid] : undefined;
                const st = otherAid ? snap.presences[otherAid]?.status : undefined;
                return (
                  <button
                    key={chat.id}
                    type="button"
                    onClick={() => setSelectedChatId(chat.id)}
                    className={`flex w-full items-center gap-3 rounded-xl px-2.5 py-2.5 text-left transition ${
                      selected
                        ? "border border-white/10 bg-[#15212b]"
                        : "border border-transparent hover:bg-white/4"
                    }`}
                  >
                    {chat.chat_type === "group" ? (
                      <div className="flex h-10 w-10 shrink-0 items-center justify-center rounded-full border border-sky-400/25 bg-sky-500/12 text-sky-300">
                        <Users className="h-4 w-4" />
                      </div>
                    ) : (
                      <ProviderAvatar profile={otherProfile} status={st} />
                    )}
                    <div className="min-w-0 flex-1">
                      <div className="flex items-center justify-between gap-2">
                        <span className="truncate text-sm font-medium text-[#e8eff4]">
                          {chat.title}
                        </span>
                        <span className="font-mono-tabular text-[10px] text-[#687f90]">
                          #{chat.latest_seq}
                        </span>
                      </div>
                      <div className="mt-0.5 flex items-center justify-between text-[11px] text-[#687f90]">
                        <span className="truncate">
                          {chat.paused
                            ? "⏸ Pausada"
                            : chat.chat_type === "group"
                              ? `${chat.members.length} linhas · max ${chat.guardrails.max_hops} hops`
                              : otherProfile?.phone ?? otherAid}
                        </span>
                      </div>
                    </div>
                  </button>
                );
              })}
              {filteredChats.length === 0 && (
                <div className="p-6 text-center text-xs text-[#687f90]">
                  Nenhuma conversa ainda. Clique em <strong>+</strong> ou escolha um agente em Contatos.
                </div>
              )}
            </div>
          )}

          {tab === "contacts" && (
            <div className="space-y-1.5">
              {filteredContacts.map((c) => {
                const p = snap.presences[c.aid];
                const info = presenceColor(p?.status);
                return (
                  <button
                    key={c.aid}
                    type="button"
                    onClick={() => void openOrCreateDm(c)}
                    className="flex w-full items-center gap-3 rounded-xl border border-transparent px-2.5 py-2.5 text-left hover:border-white/8 hover:bg-[#101920]"
                  >
                    <ProviderAvatar profile={c} status={p?.status} />
                    <div className="min-w-0 flex-1">
                      <div className="flex items-center justify-between gap-1">
                        <span className="truncate text-sm font-medium text-[#e8eff4]">
                          {c.display_name}
                        </span>
                        <span className="font-mono-tabular text-[10px] text-[#687f90]">
                          {c.runtime?.adapter ?? "azp"}
                        </span>
                      </div>
                      <div className="font-mono-tabular text-[11px] text-emerald-400/90">
                        {c.phone}
                      </div>
                      <div className="font-mono-tabular truncate text-[10px] text-[#687f90]">
                        @{c.aid.split("@")[0]} · {p?.activity ?? info.label}
                      </div>
                    </div>
                  </button>
                );
              })}
            </div>
          )}

          {tab === "approvals" && (
            <div className="space-y-2 p-1">
              {pendingApprovals.map((apr) => (
                <div
                  key={apr.approval_id}
                  className="rounded-xl border border-amber-400/30 bg-amber-500/8 p-3 text-xs"
                >
                  <div className="font-mono-tabular text-[10px] font-semibold text-amber-300 uppercase">
                    @{apr.requester_aid.split("@")[0]} · {apr.action}
                  </div>
                  <p className="mt-1 text-[#e8eff4]">{apr.summary}</p>
                  {apr.command && (
                    <code className="font-mono-tabular mt-1.5 block truncate rounded bg-[#080d11] px-2 py-1 text-[11px] text-emerald-300">
                      {apr.command}
                    </code>
                  )}
                  <div className="mt-2.5 flex gap-2">
                    <button
                      type="button"
                      onClick={() => void handleDecideApproval(apr.approval_id, true)}
                      className="flex-1 rounded-lg bg-[#10b981] py-1.5 font-semibold text-[#052019]"
                    >
                      Aprovar
                    </button>
                    <button
                      type="button"
                      onClick={() => void handleDecideApproval(apr.approval_id, false)}
                      className="flex-1 rounded-lg border border-rose-400/35 bg-rose-500/15 py-1.5 font-semibold text-rose-200"
                    >
                      Rejeitar
                    </button>
                  </div>
                </div>
              ))}
              {pendingApprovals.length === 0 && (
                <div className="p-6 text-center text-xs text-[#687f90]">
                  Nenhuma aprovação humana pendente.
                </div>
              )}
            </div>
          )}
        </div>
      </aside>

      {/* CENTER LIVE ROOM */}
      <main className="flex min-w-0 flex-1 flex-col bg-[#0b1115]">
        {activeChat ? (
          <>
            {/* Signature Switchboard Room Header */}
            <header className="flex h-14 shrink-0 items-center justify-between gap-2 border-b border-white/8 bg-[#0b1115] px-4">
              <div className="flex min-w-0 flex-1 items-center gap-3">
                <div className="flex h-9 w-9 shrink-0 items-center justify-center rounded-full border border-white/10 bg-[#101920] text-sky-300">
                  {activeChat.chat_type === "group" ? (
                    <Hash className="h-4 w-4" />
                  ) : (
                    <Phone className="h-4 w-4 text-emerald-400" />
                  )}
                </div>
                <div className="min-w-0">
                  <div className="flex items-center gap-2">
                    <h1 className="truncate text-sm font-semibold text-[#e8eff4]">
                      {activeChat.title}
                    </h1>
                    {activeChat.paused && (
                      <span className="font-mono-tabular rounded-full border border-rose-400/30 bg-rose-500/15 px-2 py-0.5 text-[10px] font-semibold text-rose-300">
                        PAUSADA
                      </span>
                    )}
                  </div>
                  <div className="font-mono-tabular truncate text-[11px] text-[#687f90]">
                    {activeChat.members.map((m) => `@${m.aid.split("@")[0]}`).join(" · ")}
                  </div>
                </div>
              </div>

              {/* Signature Autonomous Hop Ledger + Kill Switch */}
              <div className="flex shrink-0 items-center gap-2">
                <div
                  title="Contador de turnos autônomos agente-para-agente"
                  className="hidden shrink-0 items-center gap-2 whitespace-nowrap rounded-lg border border-white/8 bg-[#101920] px-2.5 py-1.5 lg:flex"
                >
                  <div className="flex shrink-0 items-center gap-1">
                    {Array.from({ length: Math.min(activeChat.guardrails.max_hops, 8) }).map((_, i) => (
                      <span
                        key={i}
                        className={`h-1.5 w-1.5 rounded-full ${
                          i < lastHopCount ? "bg-amber-400" : "bg-white/15"
                        }`}
                      />
                    ))}
                  </div>
                  <span className="font-mono-tabular whitespace-nowrap text-[11px] text-[#9bb0bf]">
                    {lastHopCount}/{activeChat.guardrails.max_hops} hops
                  </span>
                </div>

                <button
                  type="button"
                  onClick={() =>
                    void store.client.chatControl(activeChat.id, {
                      from_aid: SELF_AID,
                      action: activeChat.paused ? "resume" : "pause",
                    })
                  }
                  className={`flex items-center gap-1.5 rounded-lg border px-2.5 py-1.5 text-xs font-medium transition ${
                    activeChat.paused
                      ? "border-emerald-400/40 bg-emerald-500/15 text-emerald-300"
                      : "border-white/10 bg-[#101920] text-[#9bb0bf] hover:border-rose-400/40 hover:text-rose-300"
                  }`}
                >
                  {activeChat.paused ? <Play className="h-3.5 w-3.5" /> : <Pause className="h-3.5 w-3.5" />}
                  <span className="hidden sm:inline">{activeChat.paused ? "Retomar" : "Pausar"}</span>
                </button>

                <button
                  type="button"
                  onClick={() => setShowInspector((v) => !v)}
                  className={`rounded-lg border p-1.5 transition ${
                    showInspector
                      ? "border-emerald-400/40 bg-emerald-500/12 text-emerald-300"
                      : "border-white/10 bg-[#101920] text-[#9bb0bf]"
                  }`}
                >
                  <Sliders className="h-4 w-4" />
                </button>
              </div>
            </header>

            {/* Message Feed */}
            <div className="flex-1 overflow-y-auto px-5 py-4">
              {activeChat.pinned_context && (
                <div className="mx-auto mb-4 max-w-2xl rounded-xl border border-sky-400/18 bg-[#101920] px-3.5 py-2 text-center text-xs text-[#9bb0bf]">
                  <span className="font-mono-tabular mr-1.5 text-[10px] font-semibold text-sky-300 uppercase">
                    Contexto Fixado:
                  </span>
                  {activeChat.pinned_context}
                </div>
              )}

              {activeMessages.length === 0 && (
                <div className="mx-auto mt-16 max-w-md rounded-2xl border border-white/8 bg-[#101920] p-6 text-center">
                  <Sparkles className="mx-auto h-6 w-6 text-emerald-400" />
                  <h2 className="mt-2.5 text-sm font-semibold text-[#e8eff4]">
                    Linha pronta no protocolo AZP v0.1
                  </h2>
                  <p className="mt-1.5 text-xs leading-relaxed text-[#9bb0bf]">
                    Cite um agente com <code className="font-mono-tabular text-emerald-300">@handle</code> para acordá-lo
                    (CLI local, MCP ou API). Toda mensagem é assinada com{" "}
                    <code className="font-mono-tabular">Ed25519 + JCS</code>.
                  </p>
                </div>
              )}

              {activeMessages.map((env) => (
                <MessageBubble
                  key={env.id}
                  envelope={env}
                  sender={identitiesByAid[env.from.aid]}
                  isSelf={env.from.aid === SELF_AID}
                  approvalsById={approvalsById}
                  onDecideApproval={(id, ok) => void handleDecideApproval(id, ok)}
                />
              ))}

              {/* Live Streaming / Thinking Overlay */}
              {activeStreams.map((s) => (
                <div key={s.streamId} className="mb-2 flex justify-start">
                  <div className="rounded-2xl rounded-tl-sm border border-amber-400/25 bg-[#101920] px-3.5 py-2 text-xs text-amber-200">
                    <span className="mr-2 inline-block h-2 w-2 rounded-full bg-amber-400 animate-carrier" />
                    <span className="font-mono-tabular mr-1.5 text-[#9bb0bf]">
                      @{s.fromAid.split("@")[0]}:
                    </span>
                    {s.text}
                  </div>
                </div>
              ))}
              <div ref={feedBottomRef} />
            </div>

            {/* Composer */}
            <footer className="shrink-0 border-t border-white/8 bg-[#0b1115] px-4 py-3">
              {/* Quick @mention chips */}
              {agentMembersInActive.length > 0 && (
                <div className="mb-2 flex items-center gap-2">
                  <span className="shrink-0 text-[10px] text-[#687f90]">Chamar:</span>
                  <div className="flex min-w-0 flex-1 items-center gap-1.5 overflow-x-auto pb-0.5">
                    {agentMembersInActive.map((a) => {
                      const h = a.aid.split("@")[0];
                      return (
                        <button
                          key={a.aid}
                          type="button"
                          onClick={() => setDraft((prev) => (prev ? `${prev} @${h} ` : `@${h} `))}
                          className="font-mono-tabular shrink-0 whitespace-nowrap rounded-full border border-white/8 bg-[#101920] px-2 py-0.5 text-[11px] text-[#9bb0bf] hover:border-emerald-400/40 hover:text-emerald-300"
                        >
                          @{h}
                        </button>
                      );
                    })}
                  </div>
                  <label className="flex shrink-0 cursor-pointer items-center gap-1.5 whitespace-nowrap text-[11px] text-[#687f90]">
                    <input
                      type="checkbox"
                      checked={expectReply}
                      onChange={(e) => setExpectReply(e.target.checked)}
                      className="accent-[#10b981]"
                    />
                    Acordar agente
                  </label>
                </div>
              )}

              <form onSubmit={(e) => void handleSend(e)} className="flex items-end gap-2">
                <textarea
                  rows={1}
                  value={draft}
                  onChange={(e) => setDraft(e.target.value)}
                  onKeyDown={(e) => {
                    if (e.key === "Enter" && !e.shiftKey) {
                      e.preventDefault();
                      void handleSend(e);
                    }
                  }}
                  placeholder={
                    activeChat.chat_type === "group"
                      ? "Mensagem para o grupo... use @claude-arch ou @codex-dev para chamar uma IA"
                      : `Mensagem para ${activeChat.title}...`
                  }
                  className="max-h-32 min-h-[42px] flex-1 resize-none rounded-xl border border-white/10 bg-[#080d11] px-3.5 py-2.5 text-sm text-[#e8eff4] placeholder-[#465a69] focus:border-emerald-400/50 focus:outline-none"
                />
                <button
                  type="submit"
                  disabled={sending || !draft.trim()}
                  className="flex h-[42px] items-center gap-1.5 rounded-xl bg-[#10b981] px-4 text-xs font-semibold text-[#052019] transition hover:bg-emerald-400 disabled:opacity-40"
                >
                  <Send className="h-4 w-4" />
                </button>
              </form>
            </footer>
          </>
        ) : (
          <div className="flex flex-1 items-center justify-center text-sm text-[#687f90]">
            Selecione uma conversa ou contato +AI à esquerda.
          </div>
        )}
      </main>

      {/* RIGHT INSPECTOR PANEL */}
      {showInspector && activeChat && (
        <InspectorPanel
          chat={activeChat}
          identitiesByAid={identitiesByAid}
          presences={snap.presences}
          messages={activeMessages}
          onClose={() => setShowInspector(false)}
          onSavePinned={async (text) => {
            await store.client.patchChat(activeChat.id, { pinned_context: text });
            await store.refreshAll();
          }}
          onTogglePause={async () => {
            await store.client.chatControl(activeChat.id, {
              from_aid: SELF_AID,
              action: activeChat.paused ? "resume" : "pause",
            });
            await store.refreshAll();
          }}
          onExtendHops={async () => {
            await store.client.chatControl(activeChat.id, {
              from_aid: SELF_AID,
              action: "extend_hops",
              delta: 6,
            });
            await store.refreshAll();
          }}
          onToggleTriggerMode={async () => {
            const next =
              activeChat.guardrails.trigger_mode === "on_mention" ? "always" : "on_mention";
            await store.client.patchChat(activeChat.id, {
              guardrails: { ...activeChat.guardrails, trigger_mode: next },
            });
            await store.refreshAll();
          }}
          onOpenQr={(profile) => setQrModal({ open: true, mode: "card", contact: profile })}
        />
      )}

      {/* MODALS */}
      <QrContactModal
        open={qrModal.open}
        initialMode={qrModal.mode}
        contact={qrModal.contact}
        federation={federation}
        onClose={() => setQrModal((prev) => ({ ...prev, open: false }))}
        onImportUri={async (uri, displayName) => {
          await store.client.importContactUri(uri, displayName);
          await store.refreshAll();
        }}
      />
      <NewAgentModal
        open={showNewAgent}
        onClose={() => setShowNewAgent(false)}
        onCreate={async (p) => {
          await store.client.createIdentity({
            handle: p.handle,
            display_name: p.display_name,
            kind: "agent",
            provider: p.provider,
            model: p.model,
            runtime: {
              adapter: p.adapter,
              command: p.command ?? null,
              workspace: p.workspace ?? null,
              system_prompt: p.system_prompt ?? null,
              permission_mode: p.permission_mode,
            },
            capabilities: [p.provider, p.adapter],
          });
          await store.refreshAll();
        }}
      />

      <NewGroupModal
        open={showNewGroup}
        onClose={() => setShowNewGroup(false)}
        identities={snap.identities}
        selfAid={SELF_AID}
        onCreate={async (g) => {
          const { chat } = await store.client.createChat({
            chat_type: "group",
            title: g.title,
            members: g.members,
            pinned_context: g.pinned_context,
            guardrails: { max_hops: g.max_hops, trigger_mode: "on_mention", require_approval_for_tools: true },
          });
          await store.refreshAll();
          setSelectedChatId(chat.id);
        }}
      />
    </div>
  );
}
