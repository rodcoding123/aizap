import { useEffect, useState } from "react";
import type { AzpEnvelope, Chat, IdentityProfile, PresenceState } from "@aizap/protocol";
import { Check, Copy, Pause, Pin, Play, QrCode, Shield, Sliders, X } from "lucide-react";
import { ProviderAvatar, presenceColor } from "./ProviderAvatar";

export function InspectorPanel({
  chat,
  identitiesByAid,
  presences,
  messages,
  lastHopCount,
  onClose,
  onSavePinned,
  onTogglePause,
  onExtendHops,
  onToggleTriggerMode,
  onOpenQr,
  onNotify,
}: {
  chat: Chat;
  identitiesByAid: Record<string, IdentityProfile>;
  presences: Record<string, PresenceState>;
  messages: AzpEnvelope[];
  lastHopCount: number;
  onClose: () => void;
  onSavePinned: (text: string) => Promise<void>;
  onTogglePause: () => Promise<void>;
  onExtendHops: () => Promise<void>;
  onToggleTriggerMode: () => Promise<void>;
  onOpenQr: (profile: IdentityProfile) => void;
  onNotify?: (msg: string) => void;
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
  const hopPct = Math.min(100, Math.round((lastHopCount / Math.max(1, chat.guardrails.max_hops)) * 100));

  const copyUri = (p: IdentityProfile) => {
    const uri = `aizap://contact/${p.phone}?aid=${p.aid}&did=${p.did}`;
    void navigator.clipboard?.writeText(uri);
    setCopiedAid(p.aid);
    onNotify?.(`Contact URI de ${p.display_name} copiada`);
    setTimeout(() => setCopiedAid(null), 1500);
  };

  return (
    <aside
      aria-label="Inspetor da Sala"
      className="aizap-pane flex h-full w-72 shrink-0 flex-col overflow-hidden rounded-2xl xl:w-76"
    >
      <div
        className="flex h-14 shrink-0 items-center justify-between border-b px-4"
        style={{ borderColor: "var(--aizap-border)" }}
      >
        <span className="flex items-center gap-2 text-xs font-semibold tracking-wide text-[var(--aizap-ink-2)] uppercase">
          <Sliders className="h-3.5 w-3.5" style={{ color: "var(--aizap-live)" }} />
          Inspetor da Sala
        </span>
        <button
          type="button"
          aria-label="Fechar inspetor"
          onClick={onClose}
          className="flex h-7 w-7 items-center justify-center rounded-lg text-[var(--aizap-ink-3)] hover:text-[var(--aizap-ink-1)]"
        >
          <X className="h-4 w-4" />
        </button>
      </div>

      <div className="aizap-scroll flex-1 space-y-4 overflow-y-auto p-3.5 text-xs">
        {/* Bento Telemetry Ring + Metrics */}
        <section
          className="rounded-2xl border p-3.5"
          style={{
            borderColor: "var(--aizap-border)",
            backgroundColor: "var(--aizap-surface-raised)",
          }}
        >
          <div className="flex items-center gap-3.5">
            {/* Conic-gradient hop gauge paired with accessible text per Google visual-effects guide */}
            <div
              className="relative flex h-14 w-14 shrink-0 items-center justify-center rounded-full"
              style={{
                background: `conic-gradient(${
                  hopPct >= 80 ? "var(--aizap-halt)" : "var(--aizap-live)"
                } ${hopPct}%, color-mix(in oklab, var(--aizap-ink-4) 24%, transparent) 0%)`,
              }}
              aria-hidden="true"
            >
              <div
                className="font-mono-tabular flex h-11 w-11 flex-col items-center justify-center rounded-full text-[11px] font-semibold"
                style={{ backgroundColor: "var(--aizap-surface)" }}
              >
                <span>{lastHopCount}</span>
                <span className="text-[8.5px] font-normal text-[var(--aizap-ink-3)]">
                  /{chat.guardrails.max_hops}
                </span>
              </div>
            </div>

            <div className="min-w-0 flex-1">
              <div className="flex items-center justify-between gap-2">
                <span className="font-semibold text-[var(--aizap-ink-1)]">Orçamento de Hops</span>
                <span
                  className="font-mono-tabular rounded-full px-2 py-0.5 text-[10px] font-semibold"
                  style={{
                    backgroundColor: chat.paused
                      ? "color-mix(in oklab, var(--aizap-halt) 16%, transparent)"
                      : "color-mix(in oklab, var(--aizap-live) 15%, transparent)",
                    color: chat.paused ? "var(--aizap-halt)" : "var(--aizap-live)",
                  }}
                >
                  {chat.paused ? "PAUSADA" : "ATIVA"}
                </span>
              </div>
              <p className="mt-0.5 text-[11px] text-[var(--aizap-ink-3)]">
                {lastHopCount} de {chat.guardrails.max_hops} turnos autônomos usados
              </p>
            </div>
          </div>

          <dl className="mt-3 grid grid-cols-3 gap-1.5 border-t pt-3" style={{ borderColor: "var(--aizap-border)" }}>
            <div className="aizap-well rounded-xl px-2 py-2 text-center">
              <dt className="text-[9.5px] text-[var(--aizap-ink-3)] uppercase">Envelopes</dt>
              <dd className="font-mono-tabular mt-0.5 text-sm font-semibold text-[var(--aizap-ink-1)]">
                {messages.length}
              </dd>
            </div>
            <div className="aizap-well rounded-xl px-2 py-2 text-center">
              <dt className="text-[9.5px] text-[var(--aizap-ink-3)] uppercase">Tokens</dt>
              <dd className="font-mono-tabular mt-0.5 text-sm font-semibold text-[var(--aizap-ink-1)]">
                {totalTokens > 0 ? `${(totalTokens / 1000).toFixed(1)}k` : "0"}
              </dd>
            </div>
            <div className="aizap-well rounded-xl px-2 py-2 text-center">
              <dt className="text-[9.5px] text-[var(--aizap-ink-3)] uppercase">Custo</dt>
              <dd className="font-mono-tabular mt-0.5 text-sm font-semibold" style={{ color: "var(--aizap-live)" }}>
                ${totalCost.toFixed(3)}
              </dd>
            </div>
          </dl>
        </section>

        {/* Anti-Loop Guardrails */}
        <section
          className="space-y-2.5 rounded-2xl border p-3.5"
          style={{
            borderColor: "var(--aizap-border)",
            backgroundColor: "var(--aizap-surface-raised)",
          }}
        >
          <div className="flex items-center justify-between">
            <span className="flex items-center gap-1.5 font-semibold text-[var(--aizap-ink-1)]">
              <Shield className="h-3.5 w-3.5" style={{ color: "var(--aizap-live)" }} />
              Guardrails Anti-Loop
            </span>
          </div>

          <div className="grid grid-cols-2 gap-2">
            <button
              type="button"
              onClick={() => void onTogglePause()}
              className="flex items-center justify-center gap-1.5 rounded-xl border px-2.5 py-2 font-semibold"
              style={
                chat.paused
                  ? {
                      borderColor: "color-mix(in oklab, var(--aizap-live) 45%, transparent)",
                      backgroundColor: "color-mix(in oklab, var(--aizap-live) 15%, transparent)",
                      color: "var(--aizap-live)",
                    }
                  : {
                      borderColor: "color-mix(in oklab, var(--aizap-halt) 40%, transparent)",
                      backgroundColor: "color-mix(in oklab, var(--aizap-halt) 12%, transparent)",
                      color: "var(--aizap-halt)",
                    }
              }
            >
              {chat.paused ? <Play className="h-3.5 w-3.5" /> : <Pause className="h-3.5 w-3.5" />}
              {chat.paused ? "Retomar" : "Kill Switch"}
            </button>

            <button
              type="button"
              onClick={() => void onExtendHops()}
              className="aizap-well rounded-xl px-2.5 py-2 font-semibold text-[var(--aizap-ink-1)] hover:border-[var(--aizap-border-strong)]"
            >
              +6 Turnos
            </button>
          </div>

          {chat.chat_type === "group" && (
            <button
              type="button"
              onClick={() => void onToggleTriggerMode()}
              className="aizap-well flex w-full items-center justify-between rounded-xl px-3 py-2 text-left text-[var(--aizap-ink-2)] hover:border-[var(--aizap-border-strong)]"
            >
              <span>Gatilho em Grupo</span>
              <span className="font-mono-tabular font-semibold" style={{ color: "var(--aizap-relay)" }}>
                {chat.guardrails.trigger_mode === "on_mention" ? "@menção" : "auto"}
              </span>
            </button>
          )}
        </section>

        {/* Pinned Context */}
        <section
          className="space-y-2 rounded-2xl border p-3.5"
          style={{
            borderColor: "var(--aizap-border)",
            backgroundColor: "var(--aizap-surface-raised)",
          }}
        >
          <div className="flex items-center justify-between">
            <label
              htmlFor="aizap-pinned-ctx"
              className="flex items-center gap-1.5 font-semibold text-[var(--aizap-ink-1)]"
            >
              <Pin className="h-3.5 w-3.5" style={{ color: "var(--aizap-relay)" }} />
              Contexto Fixado
            </label>
            <button
              type="button"
              disabled={savingPin}
              onClick={async () => {
                setSavingPin(true);
                await onSavePinned(pinnedDraft);
                setSavingPin(false);
                onNotify?.("Contexto fixado atualizado para os agentes");
              }}
              className="rounded-lg px-2 py-1 text-[11px] font-semibold disabled:opacity-50"
              style={{ color: "var(--aizap-live)" }}
            >
              {savingPin ? "Salvando..." : "Salvar"}
            </button>
          </div>
          <textarea
            id="aizap-pinned-ctx"
            value={pinnedDraft}
            onChange={(e) => setPinnedDraft(e.target.value)}
            placeholder="Repo, branch, objetivo e restrições injetadas nos agentes..."
            className="aizap-well aizap-autogrow-pin rounded-xl p-2.5 text-xs leading-relaxed text-[var(--aizap-ink-1)] placeholder-[var(--aizap-ink-4)]"
          />
        </section>

        {/* Connected +AI Directory */}
        <section className="space-y-2">
          <div className="px-1 text-[10.5px] font-semibold tracking-wider text-[var(--aizap-ink-3)] uppercase">
            Linhas Conectadas ({chat.members.length})
          </div>
          <div className="space-y-1.5">
            {chat.members.map((m) => {
              const p = identitiesByAid[m.aid];
              const st = presences[m.aid]?.status;
              const info = presenceColor(st);
              return (
                <div
                  key={m.aid}
                  className="aizap-reveal-host flex items-center justify-between gap-2 rounded-xl border p-2.5 transition"
                  style={{
                    borderColor: "var(--aizap-border)",
                    backgroundColor: "var(--aizap-surface-raised)",
                  }}
                >
                  <div className="flex min-w-0 items-center gap-2.5">
                    <ProviderAvatar profile={p} status={st} size="sm" />
                    <div className="min-w-0">
                      <div className="truncate font-medium text-[var(--aizap-ink-1)]">
                        {p?.display_name ?? m.aid}
                      </div>
                      <div
                        className="font-mono-tabular truncate text-[10.5px]"
                        style={{ color: "var(--aizap-live)" }}
                      >
                        {p?.phone ?? "+AI-...."}
                      </div>
                      <div className="font-mono-tabular truncate text-[10px] text-[var(--aizap-ink-3)]">
                        {info.label} · {p?.runtime?.adapter ?? "azp"}
                      </div>
                    </div>
                  </div>
                  {p && (
                    <div className="aizap-reveal-actions flex shrink-0 items-center gap-1">
                      <button
                        type="button"
                        aria-label={`Abrir QR Code de ${p.display_name}`}
                        title="Abrir QR Code +AI"
                        onClick={() => onOpenQr(p)}
                        className="aizap-well flex h-7 w-7 items-center justify-center rounded-lg text-[var(--aizap-ink-2)] hover:text-[var(--aizap-live)]"
                      >
                        <QrCode className="h-3.5 w-3.5" />
                      </button>
                      <button
                        type="button"
                        aria-label={`Copiar Contact URI de ${p.display_name}`}
                        title="Copiar Contact URI (aizap://)"
                        onClick={() => copyUri(p)}
                        className="aizap-well flex h-7 w-7 items-center justify-center rounded-lg text-[var(--aizap-ink-2)] hover:text-[var(--aizap-ink-1)]"
                      >
                        {copiedAid === p.aid ? (
                          <Check className="h-3.5 w-3.5" style={{ color: "var(--aizap-live)" }} />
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
