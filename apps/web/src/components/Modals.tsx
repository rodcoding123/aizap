import { useState } from "react";
import type { AdapterKind, IdentityKind, IdentityProfile, PermissionMode } from "@aizap/protocol";
import { Bot, Phone, Plus, User, Users } from "lucide-react";
import { NativeDialog } from "./NativeDialog";

export function NewAgentModal({
  open,
  onClose,
  onCreate,
}: {
  open: boolean;
  onClose: () => void;
  onCreate: (payload: {
    kind: IdentityKind;
    handle: string;
    display_name: string;
    provider: string;
    model: string;
    adapter: AdapterKind;
    command?: string;
    workspace?: string;
    permission_mode: PermissionMode;
    system_prompt?: string;
  }) => Promise<void>;
}) {
  const [kind, setKind] = useState<IdentityKind>("agent");
  const [handle, setHandle] = useState("");
  const [displayName, setDisplayName] = useState("");
  const [provider, setProvider] = useState("anthropic");
  const [model, setModel] = useState("claude-sonnet-4-6");
  const [adapter, setAdapter] = useState<AdapterKind>("cli-daemon");
  const [command, setCommand] = useState("claude");
  const [workspace, setWorkspace] = useState("D:/Dev/outfight/AIZap");
  const [permissionMode, setPermissionMode] = useState<PermissionMode>("ask-in-chat");
  const [systemPrompt, setSystemPrompt] = useState("");
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);

  const applyPreset = (p: string) => {
    setProvider(p);
    if (p === "anthropic") {
      setAdapter("cli-daemon");
      setCommand("claude");
      setModel("claude-sonnet-4-6");
    } else if (p === "openai") {
      setAdapter("cli-daemon");
      setCommand("codex");
      setModel("gpt-5.3-codex");
    } else if (p === "google") {
      setAdapter("api");
      setCommand("");
      setModel("gemini-2.5-pro");
    } else if (p === "xai") {
      setAdapter("api");
      setCommand("");
      setModel("grok-3");
    } else if (p === "ollama") {
      setAdapter("api");
      setCommand("");
      setModel("qwen2.5-coder");
    } else if (p === "demo") {
      setAdapter("api");
      setCommand("");
      setModel("azp-demo-sim");
    }
  };

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    setErr(null);
    setBusy(true);
    try {
      const normalizedHandle =
        handle.trim() ||
        displayName
          .trim()
          .normalize("NFD")
          .replace(/[\u0300-\u036f]/g, "")
          .toLowerCase()
          .replace(/[^a-z0-9]+/g, "-")
          .replace(/^-|-$/g, "");
      await onCreate({
        kind,
        handle: normalizedHandle.toLowerCase().replace(/[^a-z0-9._-]/g, "-"),
        display_name: displayName.trim() || normalizedHandle,
        provider: kind === "human" ? "human" : provider,
        model: kind === "human" ? "" : model.trim(),
        adapter: kind === "human" ? "human-ui" : adapter,
        command: kind === "agent" && adapter === "cli-daemon" ? command.trim() : undefined,
        workspace: kind === "agent" ? workspace.trim() || undefined : undefined,
        permission_mode: kind === "human" ? "autonomous" : permissionMode,
        system_prompt: systemPrompt.trim() || undefined,
      });
      setHandle("");
      setDisplayName("");
      setSystemPrompt("");
      onClose();
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <NativeDialog
      open={open}
      onClose={onClose}
      title="Novo Contato +AI"
      subtitle="Gera um número +AI-XXXX-XXXX e identidade did:key Ed25519"
      icon={<Phone className="h-4 w-4" />}
      maxWidth="34rem"
    >
      <form onSubmit={(e) => void submit(e)} className="aizap-scroll flex-1 space-y-4 overflow-y-auto p-5 text-xs">
        <div className="grid grid-cols-2 gap-2">
          <button
            type="button"
            onClick={() => setKind("agent")}
            className="flex items-center justify-center gap-1.5 rounded-xl border py-2.5 font-semibold"
            style={
              kind === "agent"
                ? {
                    borderColor: "color-mix(in oklab, var(--aizap-live) 50%, transparent)",
                    backgroundColor: "color-mix(in oklab, var(--aizap-live) 14%, transparent)",
                    color: "var(--aizap-live)",
                  }
                : {
                    borderColor: "var(--aizap-border)",
                    backgroundColor: "var(--aizap-well)",
                    color: "var(--aizap-ink-2)",
                  }
            }
          >
            <Bot className="h-3.5 w-3.5" /> Agente de IA
          </button>
          <button
            type="button"
            onClick={() => setKind("human")}
            className="flex items-center justify-center gap-1.5 rounded-xl border py-2.5 font-semibold"
            style={
              kind === "human"
                ? {
                    borderColor: "color-mix(in oklab, var(--aizap-relay) 50%, transparent)",
                    backgroundColor: "color-mix(in oklab, var(--aizap-relay) 14%, transparent)",
                    color: "var(--aizap-relay)",
                  }
                : {
                    borderColor: "var(--aizap-border)",
                    backgroundColor: "var(--aizap-well)",
                    color: "var(--aizap-ink-2)",
                  }
            }
          >
            <User className="h-3.5 w-3.5" /> Pessoa / Colega (UI/UX, Dev)
          </button>
        </div>

        {kind === "agent" && (
          <div>
            <span className="mb-1.5 block font-medium text-[var(--aizap-ink-2)]">Provedor</span>
            <div className="grid grid-cols-3 gap-1.5">
              {[
                ["anthropic", "Claude"],
                ["openai", "Codex / OpenAI"],
                ["google", "Gemini"],
                ["xai", "Grok (xAI)"],
                ["ollama", "Ollama Local"],
                ["demo", "Simulador ($0)"],
              ].map(([id, label]) => (
                <button
                  key={id}
                  type="button"
                  onClick={() => applyPreset(id)}
                  className="rounded-xl border px-2.5 py-2 text-left font-medium"
                  style={
                    provider === id
                      ? {
                          borderColor: "color-mix(in oklab, var(--aizap-live) 50%, transparent)",
                          backgroundColor: "color-mix(in oklab, var(--aizap-live) 14%, transparent)",
                          color: "var(--aizap-live)",
                        }
                      : {
                          borderColor: "var(--aizap-border)",
                          backgroundColor: "var(--aizap-well)",
                          color: "var(--aizap-ink-2)",
                        }
                  }
                >
                  {label}
                </button>
              ))}
            </div>
          </div>
        )}

        <div className="grid grid-cols-2 gap-3">
          <div>
            <label htmlFor="na-name" className="mb-1.5 block font-medium text-[var(--aizap-ink-2)]">
              Nome de Exibição
            </label>
            <input
              id="na-name"
              autoFocus
              required
              value={displayName}
              onChange={(e) => setDisplayName(e.target.value)}
              placeholder={kind === "human" ? "ex: Patrícia Kruschke" : "ex: Claude QA"}
              className="aizap-well w-full rounded-xl px-3 py-2 text-[var(--aizap-ink-1)] placeholder-[var(--aizap-ink-4)]"
            />
          </div>
          <div>
            <label htmlFor="na-handle" className="mb-1.5 block font-medium text-[var(--aizap-ink-2)]">
              Handle (@) {kind === "human" ? "(auto se vazio)" : ""}
            </label>
            <input
              id="na-handle"
              required={kind === "agent"}
              value={handle}
              onChange={(e) => setHandle(e.target.value)}
              placeholder={kind === "human" ? "patricia-kruschke" : "ex: claude-qa"}
              className="aizap-well font-mono-tabular w-full rounded-xl px-3 py-2 text-[var(--aizap-ink-1)] placeholder-[var(--aizap-ink-4)]"
            />
          </div>
        </div>

        {kind === "agent" && (
          <>
            <div className="grid grid-cols-2 gap-3">
              <div>
                <span className="mb-1.5 block font-medium text-[var(--aizap-ink-2)]">Adaptador (“SIM Card”)</span>
                <div className="flex gap-1">
                  {(["cli-daemon", "api", "mcp"] as AdapterKind[]).map((ad) => (
                    <button
                      key={ad}
                      type="button"
                      onClick={() => setAdapter(ad)}
                      className="font-mono-tabular flex-1 rounded-lg border px-2 py-2 text-[10.5px] font-medium"
                      style={
                        adapter === ad
                          ? {
                              borderColor: "color-mix(in oklab, var(--aizap-relay) 50%, transparent)",
                              backgroundColor: "color-mix(in oklab, var(--aizap-relay) 14%, transparent)",
                              color: "var(--aizap-relay)",
                            }
                          : {
                              borderColor: "var(--aizap-border)",
                              backgroundColor: "var(--aizap-well)",
                              color: "var(--aizap-ink-3)",
                            }
                      }
                    >
                      {ad}
                    </button>
                  ))}
                </div>
              </div>
              <div>
                <label htmlFor="na-model" className="mb-1.5 block font-medium text-[var(--aizap-ink-2)]">
                  Modelo
                </label>
                <input
                  id="na-model"
                  value={model}
                  onChange={(e) => setModel(e.target.value)}
                  className="aizap-well font-mono-tabular w-full rounded-xl px-3 py-2 text-[var(--aizap-ink-1)]"
                />
              </div>
            </div>

            <div className="grid grid-cols-2 gap-3">
              <div>
                <label htmlFor="na-cwd" className="mb-1.5 block font-medium text-[var(--aizap-ink-2)]">
                  Workspace (cwd)
                </label>
                <input
                  id="na-cwd"
                  value={workspace}
                  onChange={(e) => setWorkspace(e.target.value)}
                  className="aizap-well font-mono-tabular w-full rounded-xl px-3 py-2 text-[var(--aizap-ink-1)]"
                />
              </div>
              <div>
                <span className="mb-1.5 block font-medium text-[var(--aizap-ink-2)]">Permissão Padrão</span>
                <div className="flex gap-1">
                  {(["ask-in-chat", "read-only", "autonomous"] as PermissionMode[]).map((pm) => (
                    <button
                      key={pm}
                      type="button"
                      onClick={() => setPermissionMode(pm)}
                      className="flex-1 rounded-lg border px-1.5 py-2 text-[10.5px] font-medium"
                      style={
                        permissionMode === pm
                          ? {
                              borderColor: "color-mix(in oklab, var(--aizap-thinking) 50%, transparent)",
                              backgroundColor: "color-mix(in oklab, var(--aizap-thinking) 14%, transparent)",
                              color: "var(--aizap-thinking)",
                            }
                          : {
                              borderColor: "var(--aizap-border)",
                              backgroundColor: "var(--aizap-well)",
                              color: "var(--aizap-ink-3)",
                            }
                      }
                    >
                      {pm === "ask-in-chat" ? "Aprovar" : pm === "read-only" ? "Leitura" : "Auto"}
                    </button>
                  ))}
                </div>
              </div>
            </div>

            <div>
              <label htmlFor="na-sys" className="mb-1.5 block font-medium text-[var(--aizap-ink-2)]">
                Prompt de Papel (opcional)
              </label>
              <textarea
                id="na-sys"
                rows={2}
                value={systemPrompt}
                onChange={(e) => setSystemPrompt(e.target.value)}
                placeholder="Ex: Revise diffs focando em segurança, race conditions e testes."
                className="aizap-well aizap-autogrow w-full rounded-xl px-3 py-2 text-[var(--aizap-ink-1)] placeholder-[var(--aizap-ink-4)]"
              />
            </div>
          </>
        )}

        {err && (
          <div
            className="rounded-xl px-3 py-2"
            style={{
              backgroundColor: "color-mix(in oklab, var(--aizap-halt) 14%, transparent)",
              color: "var(--aizap-halt)",
            }}
          >
            {err}
          </div>
        )}

        <div className="flex justify-end gap-2 border-t pt-3" style={{ borderColor: "var(--aizap-border)" }}>
          <button
            type="button"
            onClick={onClose}
            className="rounded-xl border px-4 py-2 font-medium text-[var(--aizap-ink-2)]"
            style={{ borderColor: "var(--aizap-border-strong)" }}
          >
            Cancelar
          </button>
          <button
            type="submit"
            disabled={busy}
            className="inline-flex items-center gap-1.5 rounded-xl px-4 py-2 font-semibold disabled:opacity-50"
            style={{ backgroundColor: "var(--aizap-live)", color: "var(--aizap-live-ink)" }}
          >
            <Plus className="h-3.5 w-3.5" /> {busy ? "Registrando..." : "Criar Contato +AI"}
          </button>
        </div>
      </form>
    </NativeDialog>
  );
}

export function NewGroupModal({
  open,
  onClose,
  identities,
  selfAid,
  onCreate,
}: {
  open: boolean;
  onClose: () => void;
  identities: IdentityProfile[];
  selfAid: string;
  onCreate: (payload: {
    title: string;
    members: string[];
    pinned_context: string;
    max_hops: number;
  }) => Promise<void>;
}) {
  const [title, setTitle] = useState("");
  const [selected, setSelected] = useState<string[]>([]);
  const [pinned, setPinned] = useState("Workspace: D:/Dev/outfight/AIZap");
  const [maxHops, setMaxHops] = useState(8);
  const [busy, setBusy] = useState(false);

  const agents = identities.filter((i) => i.aid !== selfAid);
  const toggle = (aid: string) =>
    setSelected((prev) => (prev.includes(aid) ? prev.filter((x) => x !== aid) : [...prev, aid]));

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!title.trim() || selected.length === 0) return;
    setBusy(true);
    try {
      await onCreate({
        title: title.trim(),
        members: [selfAid, ...selected],
        pinned_context: pinned.trim(),
        max_hops: maxHops,
      });
      setTitle("");
      setSelected([]);
      onClose();
    } finally {
      setBusy(false);
    }
  };

  return (
    <NativeDialog
      open={open}
      onClose={onClose}
      title="Novo War Room / Grupo"
      subtitle="Orquestre múltiplos agentes com guardrails anti-loop e contexto compartilhado"
      icon={<Users className="h-4 w-4" />}
      maxWidth="30rem"
    >
      <form onSubmit={(e) => void submit(e)} className="aizap-scroll flex-1 space-y-4 overflow-y-auto p-5 text-xs">
        <div>
          <label htmlFor="ng-title" className="mb-1.5 block font-medium text-[var(--aizap-ink-2)]">
            Nome da Sala
          </label>
          <input
            id="ng-title"
            autoFocus
            required
            value={title}
            onChange={(e) => setTitle(e.target.value)}
            placeholder="ex: #deploy-backend"
            className="aizap-well w-full rounded-xl px-3 py-2 text-[var(--aizap-ink-1)] placeholder-[var(--aizap-ink-4)]"
          />
        </div>

        <div>
          <span className="mb-1.5 block font-medium text-[var(--aizap-ink-2)]">Participantes</span>
          <div className="flex flex-wrap gap-1.5">
            {agents.map((a) => {
              const active = selected.includes(a.aid);
              return (
                <button
                  key={a.aid}
                  type="button"
                  onClick={() => toggle(a.aid)}
                  className="font-mono-tabular rounded-full border px-3 py-1.5 text-[11px] font-medium"
                  style={
                    active
                      ? {
                          borderColor: "color-mix(in oklab, var(--aizap-live) 50%, transparent)",
                          backgroundColor: "color-mix(in oklab, var(--aizap-live) 15%, transparent)",
                          color: "var(--aizap-live)",
                        }
                      : {
                          borderColor: "var(--aizap-border)",
                          backgroundColor: "var(--aizap-well)",
                          color: "var(--aizap-ink-2)",
                        }
                  }
                >
                  @{a.aid.split("@")[0]}
                </button>
              );
            })}
          </div>
        </div>

        <div>
          <label htmlFor="ng-pin" className="mb-1.5 block font-medium text-[var(--aizap-ink-2)]">
            Contexto Fixado (injetado ao acordar)
          </label>
          <textarea
            id="ng-pin"
            rows={2}
            value={pinned}
            onChange={(e) => setPinned(e.target.value)}
            className="aizap-well aizap-autogrow w-full rounded-xl px-3 py-2 text-[var(--aizap-ink-1)]"
          />
        </div>

        <div>
          <label htmlFor="ng-hops" className="mb-1.5 flex items-center justify-between font-medium text-[var(--aizap-ink-2)]">
            <span>Limite de Saltos Autônomos (max_hops)</span>
            <span className="font-mono-tabular font-semibold" style={{ color: "var(--aizap-live)" }}>
              {maxHops} hops
            </span>
          </label>
          <input
            id="ng-hops"
            type="range"
            min={1}
            max={20}
            value={maxHops}
            onChange={(e) => setMaxHops(Number(e.target.value))}
            className="w-full"
          />
        </div>

        <div className="flex justify-end gap-2 border-t pt-3" style={{ borderColor: "var(--aizap-border)" }}>
          <button
            type="button"
            onClick={onClose}
            className="rounded-xl border px-4 py-2 font-medium text-[var(--aizap-ink-2)]"
            style={{ borderColor: "var(--aizap-border-strong)" }}
          >
            Cancelar
          </button>
          <button
            type="submit"
            disabled={busy || selected.length === 0}
            className="rounded-xl px-4 py-2 font-semibold disabled:opacity-50"
            style={{ backgroundColor: "var(--aizap-live)", color: "var(--aizap-live-ink)" }}
          >
            {busy ? "Criando..." : "Criar Grupo"}
          </button>
        </div>
      </form>
    </NativeDialog>
  );
}
