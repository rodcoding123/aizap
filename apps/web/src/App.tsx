import { useCallback, useEffect, useMemo, useRef, useState, useSyncExternalStore } from "react";
import { AizapClient, AizapStore } from "@aizap/client-core";
import { ulid } from "@aizap/protocol";
import type { ApprovalRecord, ContentBlock, IdentityProfile } from "@aizap/protocol";
import {
  Bot,
  Command,
  Globe,
  Hash,
  KeyRound,
  Lock,
  MessageSquare,
  Mic,
  Monitor,
  Moon,
  Paperclip,
  Pause,
  Phone,
  Play,
  Plus,
  QrCode,
  Search,
  Send,
  ShieldAlert,
  Sliders,
  Sparkles,
  Square,
  Sun,
  Users,
  Wifi,
  WifiOff,
  Zap,
} from "lucide-react";
import { CommandPalette } from "./components/CommandPalette";
import { HandoffModal } from "./components/HandoffModal";
import { InspectorPanel } from "./components/InspectorPanel";
import { MessageBubble } from "./components/MessageBubble";
import { NewAgentModal, NewGroupModal } from "./components/Modals";
import { NativeDialog } from "./components/NativeDialog";
import { ProviderAvatar, presenceColor } from "./components/ProviderAvatar";
import { FederationStatusInfo, QrContactModal } from "./components/QrContactModal";
import { ToastRegion, type ToastItem } from "./components/ToastRegion";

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
const TOKEN_STORAGE_KEY = "aizap_auth_token";
const THEME_STORAGE_KEY = "aizap_theme_mode";

type SidebarTab = "chats" | "contacts" | "approvals";
type ThemeMode = "dark" | "light" | "system";

function readInitialToken(): string | null {
  if (typeof window === "undefined") return null;
  const params = new URLSearchParams(window.location.search);
  const fromUrl = params.get("token");
  if (fromUrl) {
    localStorage.setItem(TOKEN_STORAGE_KEY, fromUrl);
    params.delete("token");
    const clean = `${window.location.pathname}${params.toString() ? `?${params.toString()}` : ""}`;
    window.history.replaceState({}, "", clean);
    return fromUrl;
  }
  return localStorage.getItem(TOKEN_STORAGE_KEY);
}

function readInitialTheme(): ThemeMode {
  if (typeof window === "undefined") return "dark";
  const saved = localStorage.getItem(THEME_STORAGE_KEY);
  if (saved === "dark" || saved === "light" || saved === "system") return saved;
  return "dark";
}

function blobToBase64(blob: Blob): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onloadend = () => {
      const res = String(reader.result ?? "");
      const idx = res.indexOf(",");
      resolve(idx >= 0 ? res.slice(idx + 1) : res);
    };
    reader.onerror = reject;
    reader.readAsDataURL(blob);
  });
}

function runViewTransition(update: () => void, after?: () => void) {
  const doc = document as Document & {
    startViewTransition?: (cb: () => void) => { finished: Promise<void> };
  };
  if (typeof doc.startViewTransition === "function") {
    const vt = doc.startViewTransition(update);
    if (after) void vt.finished.finally(after);
  } else {
    update();
    if (after) queueMicrotask(after);
  }
}

export function App() {
  const [authToken, setAuthToken] = useState<string | null>(() => readInitialToken());
  const [authPromptOpen, setAuthPromptOpen] = useState(false);
  const [tokenInput, setTokenInput] = useState("");
  const [themeMode, setThemeMode] = useState<ThemeMode>(() => readInitialTheme());

  const storeRef = useRef<AizapStore | null>(null);
  if (!storeRef.current) {
    const client = new AizapClient({
      hubUrl: DEFAULT_HUB_URL,
      aid: SELF_AID,
      authToken,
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
  const [showInspector, setShowInspector] = useState(() =>
    typeof window !== "undefined" ? window.innerWidth >= 1200 : true,
  );
  const [showCommandPalette, setShowCommandPalette] = useState(false);
  const [showNewAgent, setShowNewAgent] = useState(false);
  const [showNewGroup, setShowNewGroup] = useState(false);
  const [showHandoff, setShowHandoff] = useState(false);
  const [qrModal, setQrModal] = useState<{
    open: boolean;
    mode: "card" | "import" | "pair";
    contact: IdentityProfile | null;
  }>({ open: false, mode: "card", contact: null });
  const [federation, setFederation] = useState<FederationStatusInfo | null>(null);
  const [sending, setSending] = useState(false);
  const [uploading, setUploading] = useState(false);
  const [recording, setRecording] = useState(false);
  const [hubError, setHubError] = useState<string | null>(null);
  const [toasts, setToasts] = useState<ToastItem[]>([]);

  const feedBottomRef = useRef<HTMLDivElement | null>(null);
  const roomHeadingRef = useRef<HTMLHeadingElement | null>(null);
  const composerFormRef = useRef<HTMLFormElement | null>(null);
  const fileInputRef = useRef<HTMLInputElement | null>(null);
  const recorderRef = useRef<MediaRecorder | null>(null);
  const audioChunksRef = useRef<Blob[]>([]);
  const speechTranscriptRef = useRef<string>("");
  const speechRef = useRef<{ stop?: () => void } | null>(null);

  const pushToast = useCallback((message: string, tone: ToastItem["tone"] = "success") => {
    const id = `tst_${ulid()}`;
    setToasts((prev) => [...prev.slice(-2), { id, message, tone }]);
    setTimeout(() => {
      setToasts((prev) => prev.filter((t) => t.id !== id));
    }, 4200);
  }, []);

  const dismissToast = useCallback((id: string) => {
    setToasts((prev) => prev.filter((t) => t.id !== id));
  }, []);

  // Sync theme attribute on <html> for light-dark() & native UA controls
  useEffect(() => {
    document.documentElement.dataset.theme = themeMode;
    localStorage.setItem(THEME_STORAGE_KEY, themeMode);
  }, [themeMode]);

  const cycleTheme = useCallback(() => {
    setThemeMode((prev) => {
      const next: ThemeMode = prev === "dark" ? "light" : prev === "light" ? "system" : "dark";
      pushToast(`Tema alterado para ${next === "dark" ? "Obsidian Dark" : next === "light" ? "Ceramic Light" : "Sistema"}`, "info");
      return next;
    });
  }, [pushToast]);

  // Global Ctrl+K / Cmd+K shortcut for Command Palette
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        setShowCommandPalette((v) => !v);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  const boot = () => {
    store.client.setAuthToken(authToken);
    store
      .start()
      .then(async () => {
        setHubError(null);
        setAuthPromptOpen(false);
        try {
          setFederation(await store.client.federationStatus());
        } catch {
          // optional
        }
      })
      .catch((err) => {
        const msg = err instanceof Error ? err.message : String(err);
        if (msg.includes("401")) {
          setAuthPromptOpen(true);
        } else {
          setHubError(msg);
        }
      });
  };

  useEffect(() => {
    boot();
    return () => store.stop();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [authToken]);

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

  const selectChatWithTransition = useCallback((chatId: string) => {
    runViewTransition(
      () => {
        setSelectedChatId(chatId);
        setTab("chats");
      },
      () => {
        roomHeadingRef.current?.focus({ preventScroll: true });
      },
    );
  }, []);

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
      selectChatWithTransition(existing.id);
      return;
    }
    const { chat } = await store.client.createChat({
      chat_type: "dm",
      title: contact.display_name,
      members: [SELF_AID, contact.aid],
    });
    await store.refreshAll();
    selectChatWithTransition(chat.id);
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

  const handleFileAttach = async (file: File) => {
    if (!activeChat) return;
    setUploading(true);
    try {
      const data_b64 = await blobToBase64(file);
      const { blob } = await store.client.uploadBlob({
        filename: file.name,
        mime_type: file.type || "application/octet-stream",
        data_b64,
      });
      const attachmentBlock: ContentBlock = {
        block_id: `blk_${ulid()}`,
        kind: "attachment",
        blob_id: blob.blob_id,
        filename: blob.filename ?? file.name,
        mime_type: blob.mime_type,
        size_bytes: blob.size_bytes,
        sha256: blob.sha256,
      };
      await store.client.sendManagedMessage(activeChat.id, {
        from_aid: SELF_AID,
        text: draft.trim() || undefined,
        blocks: [attachmentBlock],
        max_hops: activeChat.guardrails.max_hops,
        expect_reply: expectReply,
      });
      setDraft("");
      await store.syncChat(activeChat.id);
      pushToast(`Anexo "${file.name}" enviado`);
    } finally {
      setUploading(false);
    }
  };

  const toggleVoiceRecording = async () => {
    if (!activeChat) return;
    if (recording) {
      recorderRef.current?.stop();
      speechRef.current?.stop?.();
      setRecording(false);
      return;
    }
    try {
      const stream = await navigator.mediaDevices.getUserMedia({ audio: true });
      audioChunksRef.current = [];
      speechTranscriptRef.current = "";

      const SpeechCtor =
        (
          window as unknown as {
            SpeechRecognition?: new () => Record<string, unknown>;
            webkitSpeechRecognition?: new () => Record<string, unknown>;
          }
        ).SpeechRecognition ||
        (window as unknown as { webkitSpeechRecognition?: new () => Record<string, unknown> })
          .webkitSpeechRecognition;
      if (SpeechCtor) {
        try {
          const rec = new SpeechCtor() as {
            lang: string;
            continuous: boolean;
            interimResults: boolean;
            onresult: (ev: { results: ArrayLike<{ 0: { transcript: string } }> }) => void;
            start: () => void;
            stop: () => void;
          };
          rec.lang = "pt-BR";
          rec.continuous = true;
          rec.interimResults = false;
          rec.onresult = (ev) => {
            const texts: string[] = [];
            for (let i = 0; i < ev.results.length; i++) {
              texts.push(ev.results[i][0].transcript);
            }
            speechTranscriptRef.current = texts.join(" ").trim();
          };
          rec.start();
          speechRef.current = rec;
        } catch {
          // ignore if unavailable
        }
      }

      const mr = new MediaRecorder(stream);
      recorderRef.current = mr;
      mr.ondataavailable = (ev) => {
        if (ev.data.size > 0) audioChunksRef.current.push(ev.data);
      };
      mr.onstop = async () => {
        stream.getTracks().forEach((t) => t.stop());
        const audioBlob = new Blob(audioChunksRef.current, { type: mr.mimeType || "audio/webm" });
        if (audioBlob.size === 0) return;
        setUploading(true);
        try {
          const data_b64 = await blobToBase64(audioBlob);
          const [{ blob }, whisper] = await Promise.all([
            store.client.uploadBlob({
              filename: `voz-${Date.now()}.webm`,
              mime_type: audioBlob.type || "audio/webm",
              data_b64,
            }),
            store.client
              .transcribeAudio({ audio_b64: data_b64, mime_type: audioBlob.type || "audio/webm", language: "pt" })
              .catch(() => ({ transcript: null })),
          ]);
          const transcript = whisper.transcript || speechTranscriptRef.current || "";
          const block: ContentBlock = {
            block_id: `blk_${ulid()}`,
            kind: "attachment",
            blob_id: blob.blob_id,
            filename: blob.filename ?? "voz.webm",
            mime_type: blob.mime_type,
            size_bytes: blob.size_bytes,
            sha256: blob.sha256,
          };
          await store.client.sendManagedMessage(activeChat.id, {
            from_aid: SELF_AID,
            text: transcript ? `🎙️ ${transcript}` : undefined,
            blocks: [block],
            max_hops: activeChat.guardrails.max_hops,
            expect_reply: expectReply,
          });
          await store.syncChat(activeChat.id);
          pushToast("Áudio enviado com sucesso");
        } finally {
          setUploading(false);
        }
      };
      mr.start();
      setRecording(true);
    } catch (e) {
      setHubError(e instanceof Error ? `Microfone indisponível: ${e.message}` : "Microfone indisponível");
    }
  };

  const handleDecideApproval = async (approvalId: string, approved: boolean) => {
    await store.client.decideApproval(approvalId, {
      from_aid: SELF_AID,
      approved,
    });
    await store.refreshAll();
    if (activeChat) await store.syncChat(activeChat.id);
    pushToast(approved ? "Ação aprovada e encaminhada ao agente" : "Ação rejeitada pelo operador", approved ? "success" : "warning");
  };

  const agentMembersInActive = useMemo(() => {
    if (!activeChat) return [];
    return activeChat.members
      .map((m) => identitiesByAid[m.aid])
      .filter((p): p is IdentityProfile => Boolean(p && p.kind === "agent"));
  }, [activeChat, identitiesByAid]);

  const anyModalOpen = authPromptOpen || showCommandPalette || showHandoff || showNewAgent || showNewGroup || qrModal.open;
  const selfProfile = identitiesByAid[SELF_AID];
  const ThemeIcon = themeMode === "dark" ? Moon : themeMode === "light" ? Sun : Monitor;

  return (
    <div className="aizap-shell flex h-[100dvh] w-screen gap-2.5 overflow-hidden p-2.5">
      {/* 1. ULTRA-SLIM SPATIAL NAVIGATION RAIL */}
      <nav
        aria-label="Navegação principal"
        className="aizap-pane flex h-full w-15 shrink-0 flex-col items-center justify-between rounded-2xl py-3"
      >
        <div className="flex flex-col items-center gap-2.5">
          {/* Brand Emblem */}
          <button
            type="button"
            title="AIZap v1.0 · Paleta de Comandos (Ctrl+K)"
            aria-label="Abrir paleta de comandos"
            onClick={() => setShowCommandPalette(true)}
            className="relative flex h-10 w-10 items-center justify-center rounded-xl border"
            style={{
              backgroundColor: "color-mix(in oklab, var(--aizap-live) 16%, var(--aizap-surface-raised))",
              borderColor: "color-mix(in oklab, var(--aizap-live) 42%, transparent)",
              color: "var(--aizap-live)",
            }}
          >
            <Phone className="h-4.5 w-4.5" />
            <span
              className="absolute -right-0.5 -bottom-0.5 h-2.5 w-2.5 rounded-full border-2"
              style={{
                backgroundColor:
                  snap.connectionState === "connected" ? "var(--aizap-live)" : "var(--aizap-thinking)",
                borderColor: "var(--aizap-surface)",
              }}
            />
          </button>

          <div className="my-0.5 h-px w-7" style={{ backgroundColor: "var(--aizap-border)" }} />

          {[
            { id: "chats" as SidebarTab, label: "Conversas", icon: MessageSquare, count: snap.chats.length },
            {
              id: "contacts" as SidebarTab,
              label: "Contatos +AI",
              icon: Users,
              count: snap.identities.filter((i) => i.aid !== SELF_AID).length,
            },
            {
              id: "approvals" as SidebarTab,
              label: "Aprovações",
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
                title={item.label}
                aria-label={item.label}
                aria-current={active ? "page" : undefined}
                onClick={() => runViewTransition(() => setTab(item.id))}
                className="relative flex h-10 w-10 items-center justify-center rounded-xl border transition"
                style={
                  active
                    ? {
                        backgroundColor: "var(--aizap-surface-raised)",
                        borderColor: "var(--aizap-border-strong)",
                        color: "var(--aizap-live)",
                      }
                    : {
                        backgroundColor: "transparent",
                        borderColor: "transparent",
                        color: item.alert ? "var(--aizap-thinking)" : "var(--aizap-ink-3)",
                      }
                }
              >
                <Icon className="h-4.5 w-4.5" />
                {item.alert && (
                  <span
                    className="font-mono-tabular absolute -top-1 -right-1 flex h-4 min-w-4 items-center justify-center rounded-full px-1 text-[9px] font-bold"
                    style={{ backgroundColor: "var(--aizap-thinking)", color: "#120c00" }}
                  >
                    {item.count}
                  </span>
                )}
              </button>
            );
          })}

          <button
            type="button"
            title="Paleta de Comandos (Ctrl+K)"
            aria-label="Abrir paleta de comandos (Ctrl+K)"
            onClick={() => setShowCommandPalette(true)}
            className="flex h-10 w-10 items-center justify-center rounded-xl border border-transparent text-[var(--aizap-ink-3)] hover:text-[var(--aizap-ink-1)]"
          >
            <Command className="h-4 w-4" />
          </button>
        </div>

        <div className="flex flex-col items-center gap-2">
          <button
            type="button"
            title="Federação AZP, QR Code & Parear Celular"
            aria-label="Federação e QR Code"
            onClick={() =>
              setQrModal({
                open: true,
                mode: "card",
                contact: selfProfile ?? snap.identities[0] ?? null,
              })
            }
            className="relative flex h-9 w-9 items-center justify-center rounded-xl border text-[var(--aizap-ink-3)] hover:text-[var(--aizap-live)]"
            style={{ borderColor: "var(--aizap-border)", backgroundColor: "var(--aizap-well)" }}
          >
            <Globe className="h-4 w-4" />
            {federation?.relay_connected && (
              <span
                className="absolute -top-0.5 -right-0.5 h-2 w-2 rounded-full"
                style={{ backgroundColor: "var(--aizap-live)" }}
              />
            )}
          </button>

          <button
            type="button"
            title={`Alternar Tema (${themeMode})`}
            aria-label={`Alternar tema visual (atual: ${themeMode})`}
            onClick={cycleTheme}
            className="flex h-9 w-9 items-center justify-center rounded-xl border text-[var(--aizap-ink-3)] hover:text-[var(--aizap-ink-1)]"
            style={{ borderColor: "var(--aizap-border)", backgroundColor: "var(--aizap-well)" }}
          >
            <ThemeIcon className="h-4 w-4" />
          </button>

          <button
            type="button"
            title={selfProfile ? `${selfProfile.display_name} (${selfProfile.phone})` : "Seu Cartão +AI"}
            aria-label="Abrir meu cartão +AI"
            onClick={() =>
              setQrModal({
                open: true,
                mode: "card",
                contact: selfProfile ?? snap.identities[0] ?? null,
              })
            }
            className="rounded-xl p-0.5"
          >
            <ProviderAvatar profile={selfProfile} status="online" size="sm" />
          </button>
        </div>
      </nav>

      {/* 2. FLOATING THREAD & DIRECTORY DRAWER */}
      <aside
        aria-label="Conversas e Contatos"
        className="aizap-pane flex h-full w-64 shrink-0 flex-col overflow-hidden rounded-2xl xl:w-68"
      >
        <header
          className="flex h-14 shrink-0 items-center justify-between border-b px-4"
          style={{ borderColor: "var(--aizap-border)" }}
        >
          <div className="min-w-0">
            <div className="flex items-center gap-2">
              <span className="text-sm font-bold tracking-tight text-[var(--aizap-ink-1)]">AIZap</span>
              <span
                className="font-mono-tabular rounded-md px-1.5 py-0.5 text-[10px] font-medium text-[var(--aizap-ink-2)]"
                style={{ backgroundColor: "var(--aizap-surface-raised)" }}
              >
                AZP 0.1
              </span>
            </div>
            <div className="font-mono-tabular mt-0.5 flex items-center gap-1.5 text-[10px] text-[var(--aizap-ink-3)]">
              {snap.connectionState === "connected" ? (
                <>
                  <Wifi className="h-2.5 w-2.5" style={{ color: "var(--aizap-live)" }} />
                  <span style={{ color: "var(--aizap-live)" }}>
                    {federation?.relay_connected ? "Hub + Relay" : "Hub Local"}
                  </span>
                </>
              ) : (
                <>
                  <WifiOff className="h-2.5 w-2.5" style={{ color: "var(--aizap-thinking)" }} />
                  <span>{snap.connectionState}</span>
                </>
              )}
            </div>
          </div>

          <div className="flex items-center gap-1">
            <button
              type="button"
              title="Novo Contato (Pessoa ou Agente +AI)"
              aria-label="Novo contato ou agente"
              onClick={() => setShowNewAgent(true)}
              className="aizap-well flex h-8 w-8 items-center justify-center rounded-xl text-[var(--aizap-ink-2)] hover:text-[var(--aizap-live)]"
            >
              <Bot className="h-3.5 w-3.5" />
            </button>
            <button
              type="button"
              title="Novo War Room / Grupo"
              aria-label="Novo grupo"
              onClick={() => setShowNewGroup(true)}
              className="aizap-well flex h-8 w-8 items-center justify-center rounded-xl text-[var(--aizap-ink-2)] hover:text-[var(--aizap-relay)]"
            >
              <Plus className="h-4 w-4" />
            </button>
          </div>
        </header>

        {/* Search + Quick Cmd+K Trigger */}
        <div className="p-3 pb-2">
          <label htmlFor="aizap-sidebar-search" className="sr-only">
            Buscar sala, nome ou número +AI
          </label>
          <div className="aizap-well flex items-center gap-2 rounded-xl px-3 py-2">
            <Search className="h-3.5 w-3.5 shrink-0 text-[var(--aizap-ink-3)]" />
            <input
              id="aizap-sidebar-search"
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder="Buscar sala, nome ou +AI..."
              className="w-full bg-transparent text-xs text-[var(--aizap-ink-1)] placeholder-[var(--aizap-ink-4)] focus:outline-none"
            />
            <button
              type="button"
              onClick={() => setShowCommandPalette(true)}
              title="Abrir paleta de comandos (Ctrl+K)"
              className="font-mono-tabular shrink-0 rounded-md border px-1.5 py-0.5 text-[9.5px] text-[var(--aizap-ink-3)] hover:text-[var(--aizap-ink-1)]"
              style={{ borderColor: "var(--aizap-border)" }}
            >
              ⌘K
            </button>
          </div>
        </div>

        {/* Section Switcher Pill */}
        <div className="px-3 pb-2.5">
          <div
            className="aizap-well grid grid-cols-3 gap-1 rounded-xl p-1 text-[11px]"
            role="tablist"
            aria-label="Categorias"
          >
            {[
              { id: "chats" as SidebarTab, label: "Salas", count: snap.chats.length },
              {
                id: "contacts" as SidebarTab,
                label: "Linhas",
                count: snap.identities.filter((i) => i.aid !== SELF_AID).length,
              },
              {
                id: "approvals" as SidebarTab,
                label: "Aprovar",
                count: pendingApprovals.length,
                alert: pendingApprovals.length > 0,
              },
            ].map((item) => {
              const active = tab === item.id;
              return (
                <button
                  key={item.id}
                  type="button"
                  role="tab"
                  aria-selected={active}
                  onClick={() => runViewTransition(() => setTab(item.id))}
                  className="flex items-center justify-center gap-1 rounded-lg px-2 py-1.5 font-medium"
                  style={
                    active
                      ? {
                          backgroundColor: "var(--aizap-surface-raised)",
                          color: "var(--aizap-ink-1)",
                        }
                      : {
                          color: item.alert ? "var(--aizap-thinking)" : "var(--aizap-ink-3)",
                        }
                  }
                >
                  <span>{item.label}</span>
                  {item.count > 0 && (
                    <span
                      className="font-mono-tabular rounded-full px-1.5 text-[9.5px]"
                      style={
                        item.alert
                          ? {
                              backgroundColor: "color-mix(in oklab, var(--aizap-thinking) 22%, transparent)",
                              color: "var(--aizap-thinking)",
                            }
                          : {
                              backgroundColor: "color-mix(in oklab, var(--aizap-ink-4) 22%, transparent)",
                              color: "var(--aizap-ink-2)",
                            }
                      }
                    >
                      {item.count}
                    </span>
                  )}
                </button>
              );
            })}
          </div>
        </div>

        {hubError && (
          <div
            className="mx-3 mb-2 rounded-xl border p-2.5 text-[11px]"
            style={{
              borderColor: "color-mix(in oklab, var(--aizap-halt) 40%, transparent)",
              backgroundColor: "color-mix(in oklab, var(--aizap-halt) 12%, transparent)",
              color: "var(--aizap-halt)",
            }}
          >
            {hubError}
          </div>
        )}

        <div className="aizap-scroll flex-1 overflow-y-auto px-2.5 pb-3">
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
                    onClick={() => selectChatWithTransition(chat.id)}
                    className="flex w-full items-center gap-3 rounded-xl border px-3 py-2.5 text-left"
                    style={
                      selected
                        ? {
                            backgroundColor: "var(--aizap-surface-raised)",
                            borderColor: "var(--aizap-border-strong)",
                          }
                        : {
                            backgroundColor: "transparent",
                            borderColor: "transparent",
                          }
                    }
                  >
                    {chat.chat_type === "group" ? (
                      <div
                        className="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl border"
                        style={{
                          backgroundColor: "color-mix(in oklab, var(--aizap-relay) 14%, var(--aizap-surface-raised))",
                          borderColor: "color-mix(in oklab, var(--aizap-relay) 34%, transparent)",
                          color: "var(--aizap-relay)",
                        }}
                      >
                        <Hash className="h-4 w-4" />
                      </div>
                    ) : (
                      <ProviderAvatar profile={otherProfile} status={st} />
                    )}
                    <div className="min-w-0 flex-1">
                      <div className="flex items-center justify-between gap-2">
                        <span className="truncate text-[13.5px] font-semibold text-[var(--aizap-ink-1)]">
                          {chat.title}
                        </span>
                        <span className="font-mono-tabular shrink-0 text-[10px] text-[var(--aizap-ink-3)]">
                          #{chat.latest_seq}
                        </span>
                      </div>
                      <div className="mt-0.5 flex items-center justify-between text-[11px] text-[var(--aizap-ink-3)]">
                        <span className="font-mono-tabular truncate">
                          {chat.paused
                            ? "PAUSADA"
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
                <div className="px-4 py-10 text-center text-xs text-[var(--aizap-ink-3)]">
                  Nenhuma conversa ainda. Pressione <kbd className="font-mono-tabular">⌘K</kbd> ou escolha uma linha.
                </div>
              )}
            </div>
          )}

          {tab === "contacts" && (
            <div className="space-y-1">
              {filteredContacts.map((c) => {
                const p = snap.presences[c.aid];
                const info = presenceColor(p?.status);
                return (
                  <div
                    key={c.aid}
                    className="aizap-reveal-host flex items-center gap-2 rounded-xl border border-transparent px-2.5 py-2 hover:border-[var(--aizap-border)] hover:bg-[var(--aizap-surface-raised)]"
                  >
                    <button
                      type="button"
                      onClick={() => void openOrCreateDm(c)}
                      className="flex min-w-0 flex-1 items-center gap-3 text-left"
                    >
                      <ProviderAvatar profile={c} status={p?.status} />
                      <div className="min-w-0 flex-1">
                        <div className="flex items-center justify-between gap-1">
                          <span className="truncate text-[13px] font-semibold text-[var(--aizap-ink-1)]">
                            {c.display_name}
                          </span>
                          <span className="font-mono-tabular shrink-0 text-[9.5px] text-[var(--aizap-ink-3)]">
                            {c.kind === "human" ? "humano" : c.runtime?.adapter ?? "azp"}
                          </span>
                        </div>
                        <div className="font-mono-tabular text-[11px]" style={{ color: "var(--aizap-live)" }}>
                          {c.phone}
                        </div>
                        <div className="font-mono-tabular truncate text-[10px] text-[var(--aizap-ink-3)]">
                          @{c.aid.split("@")[0]} · {p?.activity ?? info.label}
                        </div>
                      </div>
                    </button>
                    <button
                      type="button"
                      aria-label={`QR Code de ${c.display_name}`}
                      title="Abrir Cartão QR +AI"
                      onClick={() => setQrModal({ open: true, mode: "card", contact: c })}
                      className="aizap-reveal-actions aizap-well flex h-7 w-7 shrink-0 items-center justify-center rounded-lg text-[var(--aizap-ink-2)] hover:text-[var(--aizap-live)]"
                    >
                      <QrCode className="h-3.5 w-3.5" />
                    </button>
                  </div>
                );
              })}
            </div>
          )}

          {tab === "approvals" && (
            <div className="space-y-2 p-0.5">
              {pendingApprovals.map((apr) => (
                <div
                  key={apr.approval_id}
                  className="rounded-2xl border p-3.5 text-xs"
                  style={{
                    borderColor: "color-mix(in oklab, var(--aizap-thinking) 38%, transparent)",
                    backgroundColor: "color-mix(in oklab, var(--aizap-thinking) 8%, var(--aizap-surface-raised))",
                  }}
                >
                  <div
                    className="font-mono-tabular text-[10px] font-semibold uppercase"
                    style={{ color: "var(--aizap-thinking)" }}
                  >
                    @{apr.requester_aid.split("@")[0]} · {apr.action}
                  </div>
                  <p className="mt-1.5 text-[var(--aizap-ink-1)]">{apr.summary}</p>
                  {apr.command && (
                    <code
                      className="aizap-well font-mono-tabular mt-2 block truncate rounded-lg px-2.5 py-1.5 text-[11px]"
                      style={{ color: "var(--aizap-live)" }}
                    >
                      {apr.command}
                    </code>
                  )}
                  <div className="mt-3 flex gap-2">
                    <button
                      type="button"
                      onClick={() => void handleDecideApproval(apr.approval_id, true)}
                      className="flex-1 rounded-xl py-2 font-semibold"
                      style={{ backgroundColor: "var(--aizap-live)", color: "var(--aizap-live-ink)" }}
                    >
                      Aprovar
                    </button>
                    <button
                      type="button"
                      onClick={() => void handleDecideApproval(apr.approval_id, false)}
                      className="flex-1 rounded-xl border py-2 font-semibold"
                      style={{
                        borderColor: "color-mix(in oklab, var(--aizap-halt) 42%, transparent)",
                        backgroundColor: "color-mix(in oklab, var(--aizap-halt) 12%, transparent)",
                        color: "var(--aizap-halt)",
                      }}
                    >
                      Rejeitar
                    </button>
                  </div>
                </div>
              ))}
              {pendingApprovals.length === 0 && (
                <div className="px-4 py-10 text-center text-xs text-[var(--aizap-ink-3)]">
                  Nenhuma aprovação pendente no momento.
                </div>
              )}
            </div>
          )}
        </div>
      </aside>

      {/* 3. CENTER COMMUNICATIONS STAGE (Container-Query Aware + View Transitions) */}
      <main
        className="aizap-pane aizap-room-container flex min-w-0 flex-1 flex-col overflow-hidden rounded-2xl"
        style={{ viewTransitionName: "aizap-room-stage" }}
      >
        {activeChat ? (
          <>
            {/* Top Telemetry Header */}
            <header
              className="flex h-14 shrink-0 items-center justify-between gap-3 border-b px-5"
              style={{ borderColor: "var(--aizap-border)" }}
            >
              <div className="flex min-w-0 flex-1 items-center gap-3">
                <div
                  className="flex h-9 w-9 shrink-0 items-center justify-center rounded-xl border"
                  style={{
                    backgroundColor:
                      activeChat.chat_type === "group"
                        ? "color-mix(in oklab, var(--aizap-relay) 14%, var(--aizap-surface-raised))"
                        : "color-mix(in oklab, var(--aizap-live) 14%, var(--aizap-surface-raised))",
                    borderColor:
                      activeChat.chat_type === "group"
                        ? "color-mix(in oklab, var(--aizap-relay) 34%, transparent)"
                        : "color-mix(in oklab, var(--aizap-live) 34%, transparent)",
                    color: activeChat.chat_type === "group" ? "var(--aizap-relay)" : "var(--aizap-live)",
                  }}
                >
                  {activeChat.chat_type === "group" ? <Hash className="h-4 w-4" /> : <Phone className="h-4 w-4" />}
                </div>

                <div className="min-w-0 flex-1">
                  <div className="flex min-w-0 items-center gap-2">
                    <h1
                      ref={roomHeadingRef}
                      tabIndex={-1}
                      className="min-w-0 truncate whitespace-nowrap text-[15px] font-bold tracking-tight text-[var(--aizap-ink-1)] focus:outline-none"
                    >
                      {activeChat.title}
                    </h1>
                    {activeChat.paused && (
                      <span
                        className="font-mono-tabular shrink-0 rounded-full border px-2 py-0.5 text-[10px] font-semibold"
                        style={{
                          borderColor: "color-mix(in oklab, var(--aizap-halt) 42%, transparent)",
                          backgroundColor: "color-mix(in oklab, var(--aizap-halt) 14%, transparent)",
                          color: "var(--aizap-halt)",
                        }}
                      >
                        PAUSADA
                      </span>
                    )}
                    <span
                      title="Envelopes assinados com Ed25519/JCS · OpenMLS E2EE pronto"
                      className="aizap-header-e2ee font-mono-tabular shrink-0 items-center gap-1 rounded-md border px-1.5 py-0.5 text-[10px]"
                      style={{
                        borderColor: "color-mix(in oklab, var(--aizap-live) 28%, var(--aizap-border))",
                        backgroundColor: "color-mix(in oklab, var(--aizap-live) 9%, transparent)",
                        color: "var(--aizap-live)",
                      }}
                    >
                      <Lock className="h-2.5 w-2.5" /> E2EE
                    </span>
                  </div>
                  <div className="font-mono-tabular truncate text-[11px] text-[var(--aizap-ink-3)]">
                    {activeChat.members.map((m) => `@${m.aid.split("@")[0]}`).join(" · ")}
                  </div>
                </div>
              </div>

              <div className="flex shrink-0 items-center gap-2">
                {/* Overlapping Participant Avatar Stack (Container-Query Progressive) */}
                <div className="aizap-header-avatars items-center -space-x-1.5" aria-hidden="true">
                  {activeChat.members.slice(0, 4).map((m) => (
                    <div
                      key={m.aid}
                      className="rounded-lg ring-2"
                      style={{ ["--tw-ring-color" as string]: "var(--aizap-surface)" }}
                    >
                      <ProviderAvatar profile={identitiesByAid[m.aid]} size="xs" />
                    </div>
                  ))}
                  {activeChat.members.length > 4 && (
                    <span
                      className="font-mono-tabular flex h-6 items-center justify-center rounded-lg border px-1.5 text-[10px] font-medium text-[var(--aizap-ink-2)]"
                      style={{
                        backgroundColor: "var(--aizap-surface-raised)",
                        borderColor: "var(--aizap-border)",
                      }}
                    >
                      +{activeChat.members.length - 4}
                    </span>
                  )}
                </div>

                {/* Container-Query Responsive Live Hop Gauge */}
                <div
                  title="Turnos autônomos agente-para-agente"
                  className="aizap-header-hops aizap-well shrink-0 items-center gap-2 whitespace-nowrap rounded-xl px-2.5 py-1.5"
                >
                  <div className="flex shrink-0 items-center gap-1">
                    {Array.from({ length: Math.min(activeChat.guardrails.max_hops, 8) }).map((_, i) => (
                      <span
                        key={i}
                        className="h-1.5 w-1.5 rounded-full"
                        style={{
                          backgroundColor:
                            i < lastHopCount
                              ? "var(--aizap-thinking)"
                              : "color-mix(in oklab, var(--aizap-ink-4) 38%, transparent)",
                        }}
                      />
                    ))}
                  </div>
                  <span className="font-mono-tabular whitespace-nowrap text-[11px] text-[var(--aizap-ink-2)]">
                    {lastHopCount}/{activeChat.guardrails.max_hops} hops
                  </span>
                </div>

                <button
                  type="button"
                  onClick={async () => {
                    const nextAction = activeChat.paused ? "resume" : "pause";
                    await store.client.chatControl(activeChat.id, {
                      from_aid: SELF_AID,
                      action: nextAction,
                    });
                    await store.refreshAll();
                    pushToast(
                      nextAction === "pause" ? "Kill Switch ativado — agentes pausados" : "Sala retomada",
                      nextAction === "pause" ? "warning" : "success",
                    );
                  }}
                  className="flex items-center gap-1.5 rounded-xl border px-3 py-1.5 text-xs font-semibold"
                  style={
                    activeChat.paused
                      ? {
                          borderColor: "color-mix(in oklab, var(--aizap-live) 45%, transparent)",
                          backgroundColor: "color-mix(in oklab, var(--aizap-live) 15%, transparent)",
                          color: "var(--aizap-live)",
                        }
                      : {
                          borderColor: "var(--aizap-border-strong)",
                          backgroundColor: "var(--aizap-well)",
                          color: "var(--aizap-ink-2)",
                        }
                  }
                >
                  {activeChat.paused ? <Play className="h-3.5 w-3.5" /> : <Pause className="h-3.5 w-3.5" />}
                  <span className="hidden sm:inline">{activeChat.paused ? "Retomar" : "Pausar"}</span>
                </button>

                <button
                  type="button"
                  aria-label="Alternar inspetor da sala"
                  aria-pressed={showInspector}
                  onClick={() => runViewTransition(() => setShowInspector((v) => !v))}
                  className="flex h-8 w-8 items-center justify-center rounded-xl border"
                  style={
                    showInspector
                      ? {
                          borderColor: "color-mix(in oklab, var(--aizap-live) 45%, transparent)",
                          backgroundColor: "color-mix(in oklab, var(--aizap-live) 14%, transparent)",
                          color: "var(--aizap-live)",
                        }
                      : {
                          borderColor: "var(--aizap-border-strong)",
                          backgroundColor: "var(--aizap-well)",
                          color: "var(--aizap-ink-2)",
                        }
                  }
                >
                  <Sliders className="h-4 w-4" />
                </button>
              </div>
            </header>

            {/* Editorial Message Feed with scroll-state shadow hints */}
            <div className="aizap-feed-scroll flex-1 px-4 py-4 sm:px-6">
              <div className="mx-auto flex w-full max-w-4xl flex-col">
                {activeChat.pinned_context && (
                  <div
                    className="mb-4 flex items-center justify-center gap-2 rounded-xl border px-3.5 py-2 text-center text-xs text-[var(--aizap-ink-2)]"
                    style={{
                      borderColor: "color-mix(in oklab, var(--aizap-relay) 24%, var(--aizap-border))",
                      backgroundColor: "color-mix(in oklab, var(--aizap-relay) 7%, var(--aizap-surface-raised))",
                    }}
                  >
                    <span
                      className="font-mono-tabular shrink-0 text-[10px] font-semibold tracking-wide uppercase"
                      style={{ color: "var(--aizap-relay)" }}
                    >
                      Contexto:
                    </span>
                    <span className="truncate">{activeChat.pinned_context}</span>
                  </div>
                )}

                {activeMessages.length === 0 && (
                  <div className="aizap-well mx-auto mt-14 max-w-md rounded-2xl p-6 text-center">
                    <Sparkles className="mx-auto h-6 w-6" style={{ color: "var(--aizap-live)" }} />
                    <h2 className="mt-2.5 text-sm font-semibold text-[var(--aizap-ink-1)]">
                      Linha criptografada pronta (AZP v0.1)
                    </h2>
                    <p className="text-pretty-body mt-1.5 text-xs leading-relaxed text-[var(--aizap-ink-2)]">
                      Cite um agente com{" "}
                      <code className="font-mono-tabular" style={{ color: "var(--aizap-live)" }}>
                        @handle
                      </code>
                      , envie voz/anexo ou clique em{" "}
                      <strong style={{ color: "var(--aizap-live)" }}>Templates / Handoff</strong> para enviar uma
                      passagem de bastão Dev ↔ UI/UX.
                    </p>
                  </div>
                )}

                {activeMessages.map((env, idx) => (
                  <MessageBubble
                    key={env.id}
                    envelope={env}
                    sender={identitiesByAid[env.from.aid]}
                    isSelf={env.from.aid === SELF_AID}
                    deferred={idx < activeMessages.length - 8}
                    approvalsById={approvalsById}
                    blobUrl={(id) => store.client.blobUrl(id)}
                    onDecideApproval={(id, ok) => void handleDecideApproval(id, ok)}
                    onUsePrompt={(prompt) => setDraft(prompt)}
                    onNotify={(msg) => pushToast(msg)}
                  />
                ))}

                {activeStreams.map((s) => (
                  <div key={s.streamId} className="mb-3 flex justify-start">
                    <div
                      className="rounded-2xl rounded-tl-md border px-4 py-2.5 text-xs"
                      style={{
                        borderColor: "color-mix(in oklab, var(--aizap-thinking) 35%, transparent)",
                        backgroundColor: "color-mix(in oklab, var(--aizap-thinking) 8%, var(--aizap-surface-raised))",
                        color: "var(--aizap-ink-1)",
                      }}
                    >
                      <span
                        className="animate-carrier mr-2 inline-block h-2 w-2 rounded-full"
                        style={{ backgroundColor: "var(--aizap-thinking)" }}
                      />
                      <span className="font-mono-tabular mr-1.5 text-[var(--aizap-ink-2)]">
                        @{s.fromAid.split("@")[0]}:
                      </span>
                      {s.text}
                    </div>
                  </div>
                ))}
                <div ref={feedBottomRef} />
              </div>
            </div>

            {/* Floating Glass Command Dock Composer */}
            <footer className="shrink-0 px-4 pt-1 pb-4 sm:px-6">
              <div className="aizap-dock mx-auto w-full max-w-4xl rounded-2xl p-2.5">
                <div className="mb-2 flex items-center gap-2 px-1">
                  {agentMembersInActive.length > 0 && (
                    <>
                      <span className="shrink-0 text-[10px] font-medium text-[var(--aizap-ink-3)] uppercase">
                        Chamar
                      </span>
                      <div className="min-w-0 flex-1 overflow-hidden">
                        <div className="aizap-chip-rail py-0.5">
                          {agentMembersInActive.map((a) => {
                            const h = a.aid.split("@")[0];
                            return (
                              <button
                                key={a.aid}
                                type="button"
                                onClick={() => setDraft((prev) => (prev ? `${prev} @${h} ` : `@${h} `))}
                                className="aizap-well font-mono-tabular shrink-0 whitespace-nowrap rounded-full px-2.5 py-0.5 text-[11px] text-[var(--aizap-ink-2)] hover:text-[var(--aizap-live)]"
                              >
                                @{h}
                              </button>
                            );
                          })}
                        </div>
                      </div>
                    </>
                  )}

                  <button
                    type="button"
                    onClick={() => setShowHandoff(true)}
                    className="ml-auto flex shrink-0 items-center gap-1.5 whitespace-nowrap rounded-full border px-3 py-1 text-[11px] font-semibold"
                    style={{
                      borderColor: "color-mix(in oklab, var(--aizap-live) 42%, transparent)",
                      backgroundColor: "color-mix(in oklab, var(--aizap-live) 14%, transparent)",
                      color: "var(--aizap-live)",
                    }}
                  >
                    <Zap className="h-3 w-3" /> Templates / Handoff
                  </button>

                  <label className="flex shrink-0 cursor-pointer items-center gap-1.5 whitespace-nowrap text-[11px] text-[var(--aizap-ink-2)]">
                    <input
                      type="checkbox"
                      checked={expectReply}
                      onChange={(e) => setExpectReply(e.target.checked)}
                      className="h-3.5 w-3.5"
                    />
                    Acordar
                  </label>
                </div>

                <input
                  ref={fileInputRef}
                  type="file"
                  className="hidden"
                  onChange={(e) => {
                    const file = e.target.files?.[0];
                    if (file) void handleFileAttach(file);
                    e.target.value = "";
                  }}
                />

                <form
                  ref={composerFormRef}
                  onSubmit={(e) => void handleSend(e)}
                  className="flex items-end gap-2"
                >
                  <button
                    type="button"
                    aria-label="Anexar imagem ou arquivo"
                    title="Anexar imagem, print ou arquivo"
                    disabled={uploading}
                    onClick={() => fileInputRef.current?.click()}
                    className="aizap-well flex h-10 w-10 shrink-0 items-center justify-center rounded-xl text-[var(--aizap-ink-2)] hover:text-[var(--aizap-relay)] disabled:opacity-40"
                  >
                    <Paperclip className="h-4 w-4" />
                  </button>

                  <button
                    type="button"
                    aria-label={recording ? "Parar gravação e enviar áudio" : "Gravar áudio push-to-talk"}
                    title={recording ? "Parar e enviar áudio" : "Gravar áudio push-to-talk (com transcrição)"}
                    disabled={uploading}
                    onClick={() => void toggleVoiceRecording()}
                    className="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl border"
                    style={
                      recording
                        ? {
                            borderColor: "color-mix(in oklab, var(--aizap-halt) 60%, transparent)",
                            backgroundColor: "color-mix(in oklab, var(--aizap-halt) 18%, transparent)",
                            color: "var(--aizap-halt)",
                          }
                        : {
                            borderColor: "var(--aizap-border)",
                            backgroundColor: "var(--aizap-well)",
                            color: "var(--aizap-ink-2)",
                          }
                    }
                  >
                    {recording ? <Square className="h-4 w-4" /> : <Mic className="h-4 w-4" />}
                  </button>

                  <div className="aizap-well flex min-w-0 flex-1 items-center rounded-xl px-3.5 py-2">
                    <label htmlFor="aizap-composer-input" className="sr-only">
                      Escrever mensagem para {activeChat.title}
                    </label>
                    <textarea
                      id="aizap-composer-input"
                      rows={1}
                      value={draft}
                      onChange={(e) => setDraft(e.target.value)}
                      onKeyDown={(e) => {
                        // IME-safe Enter submit per Google Modern Web Guidance
                        if (e.key === "Enter" && !e.shiftKey) {
                          e.preventDefault();
                          if (e.nativeEvent.isComposing || e.keyCode === 229) return;
                          composerFormRef.current?.requestSubmit();
                        }
                      }}
                      placeholder={
                        recording
                          ? "Gravando áudio... clique no botão vermelho para enviar"
                          : uploading
                            ? "Enviando anexo..."
                            : activeChat.chat_type === "group"
                              ? "Mensagem ou @agente..."
                              : `Mensagem para ${activeChat.title}...`
                      }
                      className="aizap-autogrow bg-transparent text-sm leading-relaxed text-[var(--aizap-ink-1)] placeholder-[var(--aizap-ink-4)] focus:outline-none"
                    />
                  </div>

                  <button
                    type="submit"
                    aria-label="Enviar mensagem"
                    disabled={sending || !draft.trim()}
                    className="flex h-10 shrink-0 items-center justify-center gap-1.5 rounded-xl px-4 text-xs font-semibold disabled:opacity-40"
                    style={{
                      backgroundColor: "var(--aizap-live)",
                      color: "var(--aizap-live-ink)",
                    }}
                  >
                    <Send className="h-4 w-4" />
                    <span className="hidden sm:inline">Enviar</span>
                  </button>
                </form>
              </div>
            </footer>
          </>
        ) : (
          <div className="flex flex-1 flex-col items-center justify-center gap-3 p-6 text-center text-sm text-[var(--aizap-ink-3)]">
            <Sparkles className="h-7 w-7" style={{ color: "var(--aizap-live)" }} />
            <p>Selecione uma conversa à esquerda ou pressione ⌘K para saltar para qualquer linha +AI.</p>
          </div>
        )}
      </main>

      {/* 4. RIGHT FLOATING INSPECTOR RAIL */}
      {showInspector && activeChat && (
        <InspectorPanel
          chat={activeChat}
          identitiesByAid={identitiesByAid}
          presences={snap.presences}
          messages={activeMessages}
          lastHopCount={lastHopCount}
          onClose={() => runViewTransition(() => setShowInspector(false))}
          onSavePinned={async (text) => {
            await store.client.patchChat(activeChat.id, { pinned_context: text });
            await store.refreshAll();
          }}
          onTogglePause={async () => {
            const action = activeChat.paused ? "resume" : "pause";
            await store.client.chatControl(activeChat.id, {
              from_aid: SELF_AID,
              action,
            });
            await store.refreshAll();
            pushToast(
              action === "pause" ? "Kill Switch ativado — agentes pausados" : "Sala retomada",
              action === "pause" ? "warning" : "success",
            );
          }}
          onExtendHops={async () => {
            await store.client.chatControl(activeChat.id, {
              from_aid: SELF_AID,
              action: "extend_hops",
              delta: 6,
            });
            await store.refreshAll();
            pushToast("+6 turnos adicionados ao orçamento de hops");
          }}
          onToggleTriggerMode={async () => {
            const next = activeChat.guardrails.trigger_mode === "on_mention" ? "always" : "on_mention";
            await store.client.patchChat(activeChat.id, {
              guardrails: { ...activeChat.guardrails, trigger_mode: next },
            });
            await store.refreshAll();
            pushToast(`Gatilho em grupo: ${next === "on_mention" ? "@menção" : "auto"}`, "info");
          }}
          onOpenQr={(profile) => setQrModal({ open: true, mode: "card", contact: profile })}
          onNotify={(msg) => pushToast(msg)}
        />
      )}

      {/* 5. NATIVE TOP-LAYER DIALOGS */}
      <NativeDialog
        open={authPromptOpen}
        dismissible={false}
        onClose={() => {}}
        title="Hub Protegido por Token"
        subtitle="Cole o Bearer token (--auth-token) ou escaneie o QR de Pareamento"
        icon={<KeyRound className="h-4 w-4" />}
        maxWidth="26rem"
      >
        <form
          onSubmit={(e) => {
            e.preventDefault();
            if (!tokenInput.trim()) return;
            localStorage.setItem(TOKEN_STORAGE_KEY, tokenInput.trim());
            setAuthToken(tokenInput.trim());
          }}
          className="space-y-4 p-5 text-xs"
        >
          <div>
            <label htmlFor="auth-tok" className="mb-1.5 block font-medium text-[var(--aizap-ink-2)]">
              Token de Acesso
            </label>
            <input
              id="auth-tok"
              autoFocus
              type="password"
              required
              value={tokenInput}
              onChange={(e) => setTokenInput(e.target.value)}
              placeholder="azp_tok_..."
              className="aizap-well font-mono-tabular w-full rounded-xl px-3 py-2.5 text-[var(--aizap-ink-1)]"
            />
          </div>
          <button
            type="submit"
            className="w-full rounded-xl py-2.5 font-semibold"
            style={{ backgroundColor: "var(--aizap-live)", color: "var(--aizap-live-ink)" }}
          >
            Desbloquear AIZap
          </button>
        </form>
      </NativeDialog>

      <CommandPalette
        open={showCommandPalette}
        chats={snap.chats}
        contacts={snap.identities.filter((i) => i.aid !== SELF_AID)}
        themeMode={themeMode}
        onClose={() => setShowCommandPalette(false)}
        onSelectChat={selectChatWithTransition}
        onOpenContactDm={(c) => void openOrCreateDm(c)}
        onOpenHandoff={() => setShowHandoff(true)}
        onOpenNewAgent={() => setShowNewAgent(true)}
        onOpenNewGroup={() => setShowNewGroup(true)}
        onOpenQr={() =>
          setQrModal({
            open: true,
            mode: "card",
            contact: selfProfile ?? snap.identities[0] ?? null,
          })
        }
        onCycleTheme={cycleTheme}
      />

      <HandoffModal
        open={showHandoff}
        defaultRecipient={activeChat?.title ?? ""}
        onClose={() => setShowHandoff(false)}
        onSend={async (h) => {
          const res = await store.client.quickSend({
            from_aid: SELF_AID,
            to: h.to,
            handoff: {
              template: h.template,
              title: h.title,
              project: h.project || null,
              branch: h.branch || null,
              from_role: h.from_role || null,
              to_role: h.to_role || null,
              summary: h.summary,
              files_or_screens: h.files_or_screens,
              decisions: h.decisions,
              open_questions: h.open_questions,
              next_steps: h.next_steps,
              ready_prompt: h.ready_prompt || null,
            },
            expect_reply: true,
          });
          if (!res.ok) {
            throw new Error(
              res.status === "ambiguous"
                ? `Destinatário ambíguo: ${res.candidates?.map((c) => c.display_name).join(", ")}`
                : `Contato ou sala '${h.to}' não encontrado.`,
            );
          }
          await store.refreshAll();
          if (res.chat_id) {
            selectChatWithTransition(res.chat_id);
            await store.syncChat(res.chat_id);
          }
          pushToast(`Handoff "${h.title}" enviado para ${h.to}`);
        }}
      />

      <QrContactModal
        open={qrModal.open}
        initialMode={qrModal.mode}
        contact={qrModal.contact}
        federation={federation}
        authToken={authToken}
        onClose={() => setQrModal((prev) => ({ ...prev, open: false }))}
        onImportUri={async (uri, displayName) => {
          await store.client.importContactUri(uri, displayName);
          await store.refreshAll();
        }}
        onNotify={(msg) => pushToast(msg)}
      />

      <NewAgentModal
        open={showNewAgent}
        onClose={() => setShowNewAgent(false)}
        onCreate={async (p) => {
          await store.client.createIdentity({
            handle: p.handle,
            display_name: p.display_name,
            kind: p.kind,
            provider: p.provider,
            model: p.model || undefined,
            runtime: {
              adapter: p.adapter,
              command: p.command ?? null,
              workspace: p.workspace ?? null,
              system_prompt: p.system_prompt ?? null,
              permission_mode: p.permission_mode,
            },
            capabilities: p.kind === "human" ? ["human", "handoff"] : [p.provider, p.adapter],
          });
          await store.refreshAll();
          pushToast(`Contato "${p.display_name}" criado com número +AI`);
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
          selectChatWithTransition(chat.id);
          pushToast(`War Room "${g.title}" criado`);
        }}
      />

      {/* 6. NATIVE TOP-LAYER TOAST POPOVER REGION */}
      <ToastRegion toasts={toasts} suppressed={anyModalOpen} onDismiss={dismissToast} />
    </div>
  );
}
