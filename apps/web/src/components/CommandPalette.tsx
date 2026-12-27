import { useEffect, useMemo, useState } from "react";
import type { Chat, IdentityProfile } from "@aizap/protocol";
import {
  Bot,
  Command,
  Globe,
  Hash,
  Moon,
  Phone,
  Plus,
  Search,
  Sun,
  Zap,
} from "lucide-react";
import { NativeDialog } from "./NativeDialog";

interface PaletteEntry {
  id: string;
  group: "Ações Rápidas" | "Conversas" | "Linhas +AI";
  label: string;
  meta?: string;
  icon: "handoff" | "agent" | "group" | "qr" | "theme" | "room" | "dm" | "contact";
  run: () => void;
}

export function CommandPalette({
  open,
  chats,
  contacts,
  themeMode,
  onClose,
  onSelectChat,
  onOpenContactDm,
  onOpenHandoff,
  onOpenNewAgent,
  onOpenNewGroup,
  onOpenQr,
  onCycleTheme,
}: {
  open: boolean;
  chats: Chat[];
  contacts: IdentityProfile[];
  themeMode: "dark" | "light" | "system";
  onClose: () => void;
  onSelectChat: (chatId: string) => void;
  onOpenContactDm: (contact: IdentityProfile) => void;
  onOpenHandoff: () => void;
  onOpenNewAgent: () => void;
  onOpenNewGroup: () => void;
  onOpenQr: () => void;
  onCycleTheme: () => void;
}) {
  const [query, setQuery] = useState("");
  const [activeIdx, setActiveIdx] = useState(0);

  useEffect(() => {
    if (open) {
      setQuery("");
      setActiveIdx(0);
    }
  }, [open]);

  const entries = useMemo<PaletteEntry[]>(() => {
    const actions: PaletteEntry[] = [
      {
        id: "act-handoff",
        group: "Ações Rápidas",
        label: "Enviar Handoff de Sessão (Dev ↔ UI/UX)",
        meta: "Templates",
        icon: "handoff",
        run: onOpenHandoff,
      },
      {
        id: "act-qr",
        group: "Ações Rápidas",
        label: "Cartão QR +AI, Federação & Parear Celular",
        meta: "E2EE · Relay",
        icon: "qr",
        run: onOpenQr,
      },
      {
        id: "act-agent",
        group: "Ações Rápidas",
        label: "Novo Contato (Pessoa ou Agente +AI)",
        meta: "Diretório",
        icon: "agent",
        run: onOpenNewAgent,
      },
      {
        id: "act-group",
        group: "Ações Rápidas",
        label: "Criar Novo War Room / Grupo Multi-IA",
        meta: "Guardrails",
        icon: "group",
        run: onOpenNewGroup,
      },
      {
        id: "act-theme",
        group: "Ações Rápidas",
        label: `Alternar Tema Visual (atual: ${themeMode})`,
        meta: "Dark / Light",
        icon: "theme",
        run: onCycleTheme,
      },
    ];

    const chatItems: PaletteEntry[] = chats.map((c) => ({
      id: `chat-${c.id}`,
      group: "Conversas",
      label: c.title,
      meta: c.chat_type === "group" ? `${c.members.length} linhas · #${c.latest_seq}` : `DM · #${c.latest_seq}`,
      icon: c.chat_type === "group" ? "room" : "dm",
      run: () => onSelectChat(c.id),
    }));

    const contactItems: PaletteEntry[] = contacts.map((c) => ({
      id: `contact-${c.aid}`,
      group: "Linhas +AI",
      label: c.display_name,
      meta: `${c.phone} · @${c.aid.split("@")[0]}`,
      icon: "contact",
      run: () => onOpenContactDm(c),
    }));

    const all = [...actions, ...chatItems, ...contactItems];
    const q = query.trim().toLowerCase();
    if (!q) return all;
    return all.filter(
      (item) =>
        item.label.toLowerCase().includes(q) ||
        (item.meta?.toLowerCase().includes(q) ?? false) ||
        item.group.toLowerCase().includes(q),
    );
  }, [
    chats,
    contacts,
    onCycleTheme,
    onOpenContactDm,
    onOpenHandoff,
    onOpenNewAgent,
    onOpenNewGroup,
    onOpenQr,
    onSelectChat,
    query,
    themeMode,
  ]);

  useEffect(() => {
    setActiveIdx(0);
  }, [query]);

  const execute = (item: PaletteEntry | undefined) => {
    if (!item) return;
    onClose();
    item.run();
  };

  const renderIcon = (kind: PaletteEntry["icon"]) => {
    switch (kind) {
      case "handoff":
        return <Zap className="h-4 w-4 text-[var(--aizap-live)]" />;
      case "qr":
        return <Globe className="h-4 w-4 text-[var(--aizap-relay)]" />;
      case "agent":
        return <Bot className="h-4 w-4 text-[var(--aizap-live)]" />;
      case "group":
        return <Plus className="h-4 w-4 text-[var(--aizap-relay)]" />;
      case "theme":
        return themeMode === "light" ? (
          <Moon className="h-4 w-4 text-[var(--aizap-thinking)]" />
        ) : (
          <Sun className="h-4 w-4 text-[var(--aizap-thinking)]" />
        );
      case "room":
        return <Hash className="h-4 w-4 text-[var(--aizap-relay)]" />;
      case "dm":
      case "contact":
        return <Phone className="h-4 w-4 text-[var(--aizap-live)]" />;
    }
  };

  return (
    <NativeDialog
      open={open}
      onClose={onClose}
      title="Paleta de Comandos"
      subtitle="Salte entre salas, disque +AI ou inicie um Handoff sem tirar a mão do teclado"
      icon={<Command className="h-4 w-4" />}
      maxWidth="36rem"
    >
      <div className="border-b px-4 py-3" style={{ borderColor: "var(--aizap-border)" }}>
        <label htmlFor="aizap-cmd-search" className="sr-only">
          Buscar comando, sala ou contato +AI
        </label>
        <div className="aizap-well flex items-center gap-2.5 rounded-xl px-3 py-2.5">
          <Search className="h-4 w-4 shrink-0 text-[var(--aizap-ink-3)]" />
          <input
            id="aizap-cmd-search"
            autoFocus
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "ArrowDown") {
                e.preventDefault();
                setActiveIdx((i) => Math.min(entries.length - 1, i + 1));
              } else if (e.key === "ArrowUp") {
                e.preventDefault();
                setActiveIdx((i) => Math.max(0, i - 1));
              } else if (e.key === "Enter") {
                e.preventDefault();
                if (e.nativeEvent.isComposing || e.keyCode === 229) return;
                execute(entries[activeIdx]);
              }
            }}
            placeholder="Digite um comando, nome, @handle ou +AI-XXXX-XXXX..."
            className="w-full bg-transparent text-sm text-[var(--aizap-ink-1)] placeholder-[var(--aizap-ink-4)] focus:outline-none"
          />
          <kbd
            className="font-mono-tabular hidden rounded-md border px-1.5 py-0.5 text-[10px] text-[var(--aizap-ink-3)] sm:inline"
            style={{ borderColor: "var(--aizap-border)" }}
          >
            ESC
          </kbd>
        </div>
      </div>

      <div className="aizap-scroll max-h-80 overflow-y-auto p-2">
        {entries.length === 0 ? (
          <div className="py-10 text-center text-xs text-[var(--aizap-ink-3)]">
            Nenhum comando ou linha +AI encontrado para “{query}”.
          </div>
        ) : (
          <div className="space-y-1">
            {entries.map((item, idx) => {
              const selected = idx === activeIdx;
              return (
                <button
                  key={item.id}
                  type="button"
                  onMouseEnter={() => setActiveIdx(idx)}
                  onClick={() => execute(item)}
                  className="flex w-full items-center justify-between gap-3 rounded-xl px-3 py-2.5 text-left text-xs transition"
                  style={{
                    backgroundColor: selected ? "var(--aizap-surface-raised)" : "transparent",
                    border: selected ? "1px solid var(--aizap-border-strong)" : "1px solid transparent",
                  }}
                >
                  <span className="flex min-w-0 items-center gap-2.5">
                    {renderIcon(item.icon)}
                    <span className="truncate font-medium text-[var(--aizap-ink-1)]">{item.label}</span>
                  </span>
                  <span className="font-mono-tabular shrink-0 text-[10px] text-[var(--aizap-ink-3)]">
                    {item.meta ?? item.group}
                  </span>
                </button>
              );
            })}
          </div>
        )}
      </div>

      <div
        className="font-mono-tabular flex items-center justify-between border-t px-4 py-2 text-[10px] text-[var(--aizap-ink-3)]"
        style={{ borderColor: "var(--aizap-border)", backgroundColor: "var(--aizap-well)" }}
      >
        <span>↑↓ navegar · Enter executar</span>
        <span>Ctrl+K / ⌘K</span>
      </div>
    </NativeDialog>
  );
}
