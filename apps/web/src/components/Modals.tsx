import { useState } from "react";
import type { AdapterKind, IdentityKind, IdentityProfile, PermissionMode } from "@aizap/protocol";
import { Bot, Plus, Phone, User, Users, X } from "lucide-react";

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

  if (!open) return null;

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
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 p-4 backdrop-blur-xs">
      <div className="w-full max-w-lg rounded-2xl border border-white/12 bg-[#101920] p-5">
        <div className="flex items-center justify-between border-b border-white/8 pb-3">
          <div className="flex items-center gap-2">
            <Phone className="h-4 w-4 text-emerald-400" />
            <h2 className="text-sm font-semibold text-[#e8eff4]">Novo Contato · Pessoa ou Agente +AI</h2>
          </div>
          <button type="button" onClick={onClose} className="text-[#687f90] hover:text-[#e8eff4]">
            <X className="h-4 w-4" />
          </button>
        </div>

        <form onSubmit={submit} className="mt-4 space-y-3.5 text-xs">
          <div className="grid grid-cols-2 gap-1.5">
            <button
              type="button"
              onClick={() => setKind("agent")}
              className={`flex items-center justify-center gap-1.5 rounded-lg border py-2 font-medium ${
                kind === "agent"
                  ? "border-emerald-400/50 bg-emerald-500/15 text-emerald-200"
                  : "border-white/8 bg-[#080d11] text-[#9bb0bf]"
              }`}
            >
              <Bot className="h-3.5 w-3.5" /> Agente de IA
            </button>
            <button
              type="button"
              onClick={() => setKind("human")}
              className={`flex items-center justify-center gap-1.5 rounded-lg border py-2 font-medium ${
                kind === "human"
                  ? "border-sky-400/50 bg-sky-500/15 text-sky-200"
                  : "border-white/8 bg-[#080d11] text-[#9bb0bf]"
              }`}
            >
              <User className="h-3.5 w-3.5" /> Pessoa / Colega (UI/UX, Dev)
            </button>
          </div>

          {kind === "agent" && (
          <div>
            <label className="mb-1.5 block text-[#9bb0bf]">Provedor</label>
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
                  className={`rounded-lg border px-2.5 py-2 text-left font-medium transition ${
                    provider === id
                      ? "border-emerald-400/50 bg-emerald-500/15 text-emerald-200"
                      : "border-white/8 bg-[#080d11] text-[#9bb0bf] hover:border-white/15"
                  }`}
                >
                  {label}
                </button>
              ))}
            </div>
          </div>
          )}

          <div className="grid grid-cols-2 gap-3">
            <div>
              <label className="mb-1 block text-[#9bb0bf]">Nome de Exibição</label>
              <input
                required
                value={displayName}
                onChange={(e) => setDisplayName(e.target.value)}
                placeholder={kind === "human" ? "ex: Patrícia Kruschke" : "ex: Claude QA"}
                className="w-full rounded-lg border border-white/10 bg-[#080d11] px-3 py-2 text-[#e8eff4] focus:border-emerald-400/60 focus:outline-none"
              />
            </div>
            <div>
              <label className="mb-1 block text-[#9bb0bf]">Handle (@) {kind === "human" ? "(auto se vazio)" : ""}</label>
              <input
                required={kind === "agent"}
                value={handle}
                onChange={(e) => setHandle(e.target.value)}
                placeholder={kind === "human" ? "patricia-kruschke" : "ex: claude-qa"}
                className="font-mono-tabular w-full rounded-lg border border-white/10 bg-[#080d11] px-3 py-2 text-[#e8eff4] focus:border-emerald-400/60 focus:outline-none"
              />
            </div>
          </div>

          {kind === "agent" && (
          <>

          <div className="grid grid-cols-2 gap-3">
            <div>
              <label className="mb-1 block text-[#9bb0bf]">Adaptador ("SIM Card")</label>
              <div className="flex gap-1">
                {(["cli-daemon", "api", "mcp"] as AdapterKind[]).map((ad) => (
                  <button
                    key={ad}
                    type="button"
                    onClick={() => setAdapter(ad)}
                    className={`flex-1 rounded-md border px-2 py-1.5 font-mono-tabular text-[11px] ${
                      adapter === ad
                        ? "border-sky-400/50 bg-sky-500/15 text-sky-200"
                        : "border-white/8 bg-[#080d11] text-[#687f90]"
                    }`}
                  >
                    {ad}
                  </button>
                ))}
              </div>
            </div>
            <div>
              <label className="mb-1 block text-[#9bb0bf]">Modelo</label>
              <input
                value={model}
                onChange={(e) => setModel(e.target.value)}
                className="font-mono-tabular w-full rounded-lg border border-white/10 bg-[#080d11] px-3 py-2 text-[#e8eff4] focus:border-emerald-400/60 focus:outline-none"
              />
            </div>
          </div>

          <div className="grid grid-cols-2 gap-3">
            <div>
              <label className="mb-1 block text-[#9bb0bf]">Workspace (cwd)</label>
              <input
                value={workspace}
                onChange={(e) => setWorkspace(e.target.value)}
                className="font-mono-tabular w-full rounded-lg border border-white/10 bg-[#080d11] px-3 py-2 text-[#e8eff4] focus:border-emerald-400/60 focus:outline-none"
              />
            </div>
            <div>
              <label className="mb-1 block text-[#9bb0bf]">Permissão Padrão</label>
              <div className="flex gap-1">
                {(["ask-in-chat", "read-only", "autonomous"] as PermissionMode[]).map((pm) => (
                  <button
                    key={pm}
                    type="button"
                    onClick={() => setPermissionMode(pm)}
                    className={`flex-1 rounded-md border px-1.5 py-1.5 text-[10px] ${
                      permissionMode === pm
                        ? "border-amber-400/50 bg-amber-500/15 text-amber-200"
                        : "border-white/8 bg-[#080d11] text-[#687f90]"
                    }`}
                  >
                    {pm === "ask-in-chat" ? "Aprovar" : pm === "read-only" ? "Leitura" : "Auto"}
                  </button>
                ))}
              </div>
            </div>
          </div>

          <div>
            <label className="mb-1 block text-[#9bb0bf]">Prompt de Papel (opcional)</label>
            <textarea
              rows={2}
              value={systemPrompt}
              onChange={(e) => setSystemPrompt(e.target.value)}
              placeholder="Ex: Revise diffs focando em segurança, race conditions e testes."
              className="w-full rounded-lg border border-white/10 bg-[#080d11] px-3 py-2 text-[#e8eff4] focus:border-emerald-400/60 focus:outline-none"
            />
          </div>
          </>
          )}

          {err && <div className="rounded-lg bg-rose-500/15 px-3 py-2 text-rose-300">{err}</div>}

          <div className="flex justify-end gap-2 pt-2">
            <button
              type="button"
              onClick={onClose}
              className="rounded-lg border border-white/10 px-4 py-2 text-[#9bb0bf] hover:bg-white/5"
            >
              Cancelar
            </button>
            <button
              type="submit"
              disabled={busy}
              className="flex items-center gap-1.5 rounded-lg bg-[#10b981] px-4 py-2 font-semibold text-[#052019] hover:bg-emerald-400 disabled:opacity-50"
            >
              <Plus className="h-3.5 w-3.5" /> {busy ? "Registrando..." : "Criar Contato +AI"}
            </button>
          </div>
        </form>
      </div>
    </div>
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

  if (!open) return null;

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
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 p-4 backdrop-blur-xs">
      <div className="w-full max-w-md rounded-2xl border border-white/12 bg-[#101920] p-5">
        <div className="flex items-center justify-between border-b border-white/8 pb-3">
          <div className="flex items-center gap-2">
            <Users className="h-4 w-4 text-sky-400" />
            <h2 className="text-sm font-semibold text-[#e8eff4]">Novo Grupo / War Room</h2>
          </div>
          <button type="button" onClick={onClose} className="text-[#687f90] hover:text-[#e8eff4]">
            <X className="h-4 w-4" />
          </button>
        </div>

        <form onSubmit={submit} className="mt-4 space-y-3.5 text-xs">
          <div>
            <label className="mb-1 block text-[#9bb0bf]">Nome da Sala</label>
            <input
              required
              value={title}
              onChange={(e) => setTitle(e.target.value)}
              placeholder="ex: #deploy-backend"
              className="w-full rounded-lg border border-white/10 bg-[#080d11] px-3 py-2 text-[#e8eff4] focus:border-emerald-400/60 focus:outline-none"
            />
          </div>

          <div>
            <label className="mb-1.5 block text-[#9bb0bf]">Agentes Participantes</label>
            <div className="flex flex-wrap gap-1.5">
              {agents.map((a) => {
                const active = selected.includes(a.aid);
                return (
                  <button
                    key={a.aid}
                    type="button"
                    onClick={() => toggle(a.aid)}
                    className={`rounded-full border px-2.5 py-1 text-xs transition ${
                      active
                        ? "border-emerald-400/50 bg-emerald-500/15 text-emerald-200"
                        : "border-white/10 bg-[#080d11] text-[#9bb0bf] hover:border-white/20"
                    }`}
                  >
                    @{a.aid.split("@")[0]}
                  </button>
                );
              })}
            </div>
          </div>

          <div>
            <label className="mb-1 block text-[#9bb0bf]">Contexto Fixado (injetado ao acordar)</label>
            <textarea
              rows={2}
              value={pinned}
              onChange={(e) => setPinned(e.target.value)}
              className="w-full rounded-lg border border-white/10 bg-[#080d11] px-3 py-2 text-[#e8eff4] focus:border-emerald-400/60 focus:outline-none"
            />
          </div>

          <div>
            <label className="mb-1 block text-[#9bb0bf]">Limite de Saltos Autônomos (max_hops): {maxHops}</label>
            <input
              type="range"
              min={1}
              max={20}
              value={maxHops}
              onChange={(e) => setMaxHops(Number(e.target.value))}
              className="w-full accent-[#10b981]"
            />
          </div>

          <div className="flex justify-end gap-2 pt-2">
            <button
              type="button"
              onClick={onClose}
              className="rounded-lg border border-white/10 px-4 py-2 text-[#9bb0bf] hover:bg-white/5"
            >
              Cancelar
            </button>
            <button
              type="submit"
              disabled={busy || selected.length === 0}
              className="rounded-lg bg-[#10b981] px-4 py-2 font-semibold text-[#052019] hover:bg-emerald-400 disabled:opacity-50"
            >
              {busy ? "Criando..." : "Criar Grupo"}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}
