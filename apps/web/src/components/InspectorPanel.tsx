import { useEffect, useState } from "react";
import type { AzpEnvelope, Chat, IdentityProfile, PresenceState } from "@aizap/protocol";
import { Copy, Check, Pause, Play, Pin, QrCode, Shield, Sliders, X } from "lucide-react";
import { ProviderAvatar, presenceColor } from "./ProviderAvatar";

export function InspectorPanel({
  chat,
  identitiesByAid,
  presences,
  messages,
  onClose,
  onSavePinned,
  onTogglePause,
  onExtendHops,
  onToggleTriggerMode,
  onOpenQr,
}: {
  chat: Chat;
  identitiesByAid: Record<string, IdentityProfile>;
  presences: Record<string, PresenceState>;
  messages: AzpEnvelope[];
  onClose: () => void;
  onSavePinned: (text: string) => Promise<void>;
  onTogglePause: () => Promise<void>;
  onExtendHops: () => Promise<void>;
  onToggleTriggerMode: () => Promise<void>;
  onOpenQr: (profile: IdentityProfile) => void;
}) {
  const [pinnedDraft, setPinnedDraft] = useState(chat.pinned_context ?? "");
  const [copiedAid, setCopiedAid] = useState<string | null>(null);
  const [savingPin, setSavingPin] = useState(false);

  useEffect(() => {
    setPinnedDraft(chat.pinned_context ?? "");
  }, [chat.id, chat.pinned_context]);

  const totalCost = messages.reduce((sum, m) => sum + (m.meta?.cost_usd ?? 0), 0);
  const totalTokens = messages.reduce(
    (sum, m) => sum + (m.meta?.tokens_in ?? 0) + (m.meta?.tokens_out ?? 0),
    0,
  );

  const copyUri = (p: IdentityProfile) => {
    const uri = `aizap://contact/${p.phone}?aid=${p.aid}&did=${p.did}`;
    void navigator.clipboard?.writeText(uri);
    setCopiedAid(p.aid);
    setTimeout(() => setCopiedAid(null), 1500);
  };

  return (
    <aside className="flex h-full w-72 shrink-0 flex-col border-l border-white/8 bg-[#0b1115] xl:w-80">
      <div className="flex h-14 items-center justify-between border-b border-white/8 px-4">
        <span className="flex items-center gap-2 text-xs font-semibold tracking-wide text-[#9bb0bf] uppercase">
          <Sliders className="h-3.5 w-3.5 text-emerald-400" />
          Inspetor da Sala
        </span>
        <button type="button" onClick={onClose} className="text-[#687f90] hover:text-[#e8eff4]">
          <X className="h-4 w-4" />
        </button>
      </div>

      <div className="flex-1 space-y-5 overflow-y-auto p-4 text-xs">
        {/* Guardrails */}
        <section className="space-y-2.5 rounded-xl border border-white/8 bg-[#101920] p-3.5">
          <div className="flex items-center justify-between">
            <span className="flex items-center gap-1.5 font-semibold text-[#e8eff4]">
              <Shield className="h-3.5 w-3.5 text-emerald-400" />
              Guardrails Anti-Loop
            </span>
            <span className="font-mono-tabular rounded bg-white/6 px-1.5 py-0.5 text-[10px] text-[#9bb0bf]">
              max {chat.guardrails.max_hops} hops
            </span>
          </div>

          <div className="grid grid-cols-2 gap-2 pt-1">
            <button
              type="button"
              onClick={() => void onTogglePause()}
              className={`flex items-center justify-center gap-1.5 rounded-lg border px-2.5 py-2 font-semibold transition ${
                chat.paused
                  ? "border-emerald-400/40 bg-emerald-500/15 text-emerald-300"
                  : "border-rose-400/35 bg-rose-500/12 text-rose-300 hover:bg-rose-500/20"
              }`}
            >
              {chat.paused ? <Play className="h-3.5 w-3.5" /> : <Pause className="h-3.5 w-3.5" />}
              {chat.paused ? "Retomar" : "Kill Switch"}
            </button>

            <button
              type="button"
              onClick={() => void onExtendHops()}
              className="rounded-lg border border-white/10 bg-[#080d11] px-2.5 py-2 font-medium text-[#e8eff4] hover:border-white/20"
            >
              +6 Turnos
            </button>
          </div>

          {chat.chat_type === "group" && (
            <button
              type="button"
              onClick={() => void onToggleTriggerMode()}
              className="flex w-full items-center justify-between rounded-lg border border-white/8 bg-[#080d11] px-3 py-2 text-left text-[#9bb0bf] hover:border-white/15"
            >
              <span>Gatilho em Grupo</span>
              <span className="font-mono-tabular text-sky-300">
                {chat.guardrails.trigger_mode === "on_mention" ? "@menção" : "auto"}
              </span>
            </button>
          )}
        </section>

        {/* Pinned Context */}
        <section className="space-y-2 rounded-xl border border-white/8 bg-[#101920] p-3.5">
          <div className="flex items-center justify-between">
            <span className="flex items-center gap-1.5 font-semibold text-[#e8eff4]">
              <Pin className="h-3.5 w-3.5 text-sky-400" />
              Contexto Fixado
            </span>
            <button
              type="button"
              disabled={savingPin}
              onClick={async () => {
                setSavingPin(true);
                await onSavePinned(pinnedDraft);
                setSavingPin(false);
              }}
              className="text-[11px] font-medium text-emerald-400 hover:text-emerald-300 disabled:opacity-50"
            >
              {savingPin ? "Salvando..." : "Salvar"}
            </button>
          </div>
          <textarea
            rows={3}
            value={pinnedDraft}
            onChange={(e) => setPinnedDraft(e.target.value)}
            placeholder="Repo, branch, objetivo e restrições injetadas nos agentes..."
            className="w-full rounded-lg border border-white/8 bg-[#080d11] p-2 text-xs text-[#e8eff4] focus:border-emerald-400/50 focus:outline-none"
          />
        </section>

        {/* Telemetry */}
        <section className="grid grid-cols-3 gap-2">
          <div className="rounded-xl border border-white/8 bg-[#101920] p-2.5 text-center">
            <div className="font-mono-tabular text-base font-semibold text-[#e8eff4]">{messages.length}</div>
            <div className="text-[10px] text-[#687f90]">Envelopes</div>
          </div>
          <div className="rounded-xl border border-white/8 bg-[#101920] p-2.5 text-center">
            <div className="font-mono-tabular text-base font-semibold text-[#e8eff4]">
              {totalTokens > 0 ? `${(totalTokens / 1000).toFixed(1)}k` : "0"}
            </div>
            <div className="text-[10px] text-[#687f90]">Tokens</div>
          </div>
          <div className="rounded-xl border border-white/8 bg-[#101920] p-2.5 text-center">
            <div className="font-mono-tabular text-base font-semibold text-emerald-300">
              ${totalCost.toFixed(3)}
            </div>
            <div className="text-[10px] text-[#687f90]">Custo</div>
          </div>
        </section>

        {/* Members / Phone Directory */}
        <section className="space-y-2">
          <div className="text-[11px] font-semibold tracking-wide text-[#687f90] uppercase">
            Linhas Conectadas ({chat.members.length})
          </div>
          <div className="space-y-2">
            {chat.members.map((m) => {
              const p = identitiesByAid[m.aid];
              const st = presences[m.aid]?.status;
              const info = presenceColor(st);
              return (
                <div
                  key={m.aid}
                  className="flex items-center justify-between gap-2 rounded-xl border border-white/8 bg-[#101920] p-2.5"
                >
                  <div className="flex min-w-0 items-center gap-2.5">
                    <ProviderAvatar profile={p} status={st} size="sm" />
                    <div className="min-w-0">
                      <div className="truncate font-medium text-[#e8eff4]">
                        {p?.display_name ?? m.aid}
                      </div>
                      <div className="font-mono-tabular truncate text-[10px] text-emerald-400/90">
                        {p?.phone ?? "+AI-...."}
                      </div>
                      <div className="font-mono-tabular truncate text-[10px] text-[#687f90]">
                        {info.label} · {p?.runtime?.adapter ?? "azp"}
                      </div>
                    </div>
                  </div>
                  {p && (
                    <div className="flex shrink-0 items-center gap-1">
                      <button
                        type="button"
                        title="Abrir QR Code +AI"
                        onClick={() => onOpenQr(p)}
                        className="rounded-md border border-white/8 p-1.5 text-[#687f90] hover:border-emerald-400/40 hover:text-emerald-300"
                      >
                        <QrCode className="h-3.5 w-3.5" />
                      </button>
                      <button
                        type="button"
                        title="Copiar Contact URI (aizap://contact/...)"
                        onClick={() => copyUri(p)}
                        className="rounded-md border border-white/8 p-1.5 text-[#687f90] hover:border-white/20 hover:text-[#e8eff4]"
                      >
                        {copiedAid === p.aid ? (
                          <Check className="h-3.5 w-3.5 text-emerald-400" />
                        ) : (
                          <Copy className="h-3.5 w-3.5" />
                        )}
                      </button>
                    </div>
                  )}
                </div>
              );
            })}
          </div>
        </section>
      </div>
    </aside>
  );
}
