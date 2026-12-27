import { useState } from "react";
import type { ApprovalRecord, AzpEnvelope, ContentBlock, IdentityProfile } from "@aizap/protocol";
import {
  ArrowRight,
  Check,
  CheckCheck,
  ChevronDown,
  ChevronRight,
  Code2,
  Copy,
  FileDiff,
  GitBranch,
  Lock,
  Paperclip,
  Play,
  ShieldAlert,
  Sparkles,
  Terminal,
  Wrench,
  X,
  Zap,
} from "lucide-react";
import { ProviderAvatar, providerAccentColor } from "./ProviderAvatar";

function formatTime(ts: number) {
  return new Date(ts).toLocaleTimeString("pt-BR", { hour: "2-digit", minute: "2-digit" });
}

function renderRichInline(text: string) {
  const tokenRe = /(\*\*[^*]+\*\*|`[^`]+`|@[a-zA-Z0-9][a-zA-Z0-9._@-]*)/g;
  const parts = text.split(tokenRe);
  return parts.map((part, idx) => {
    if (part.startsWith("**") && part.endsWith("**") && part.length > 4) {
      return (
        <strong key={idx} className="font-semibold text-[var(--aizap-ink-1)]">
          {part.slice(2, -2)}
        </strong>
      );
    }
    if (part.startsWith("`") && part.endsWith("`") && part.length > 2) {
      return (
        <code
          key={idx}
          className="font-mono-tabular rounded-md border px-1.5 py-0.5 text-[0.86em]"
          style={{
            backgroundColor: "var(--aizap-well)",
            borderColor: "var(--aizap-border)",
            color: "var(--aizap-relay)",
          }}
        >
          {part.slice(1, -1)}
        </code>
      );
    }
    if (part.startsWith("@")) {
      return (
        <span
          key={idx}
          className="font-mono-tabular rounded-md px-1.5 py-0.5 text-[0.9em] font-medium"
          style={{
            backgroundColor: "color-mix(in oklab, var(--aizap-live) 16%, transparent)",
            color: "var(--aizap-live)",
          }}
        >
          {part}
        </span>
      );
    }
    return <span key={idx}>{part}</span>;
  });
}

function CollapsibleDiff({
  path,
  unifiedDiff,
  additions,
  deletions,
}: {
  path: string;
  unifiedDiff: string;
  additions?: number;
  deletions?: number;
}) {
  const [open, setOpen] = useState(true);
  return (
    <div className="aizap-well mt-2.5 overflow-hidden rounded-xl">
      <button
        type="button"
        aria-expanded={open}
        onClick={() => setOpen((v) => !v)}
        className="flex w-full items-center justify-between px-3 py-2 text-left text-xs text-[var(--aizap-ink-2)] hover:text-[var(--aizap-ink-1)]"
      >
        <span className="font-mono-tabular flex min-w-0 items-center gap-2 truncate">
          {open ? <ChevronDown className="h-3.5 w-3.5 shrink-0" /> : <ChevronRight className="h-3.5 w-3.5 shrink-0" />}
          <FileDiff className="h-3.5 w-3.5 shrink-0" style={{ color: "var(--aizap-relay)" }} />
          <span className="truncate">{path}</span>
        </span>
        <span className="font-mono-tabular flex shrink-0 items-center gap-2 text-[11px]">
          {additions !== undefined && <span style={{ color: "var(--aizap-live)" }}>+{additions}</span>}
          {deletions !== undefined && <span style={{ color: "var(--aizap-halt)" }}>-{deletions}</span>}
        </span>
      </button>
      <div
        className="aizap-expandable"
        style={{
          blockSize: open ? "auto" : "0px",
          opacity: open ? 1 : 0,
        }}
        aria-hidden={!open}
      >
        <pre
          className="font-mono-tabular aizap-scroll max-h-64 overflow-auto border-t p-3 text-[11px] leading-relaxed"
          style={{ borderColor: "var(--aizap-border-subtle)" }}
        >
          {unifiedDiff.split("\n").map((line, i) => {
            const isAdd = line.startsWith("+");
            const isDel = line.startsWith("-");
            return (
              <div
                key={i}
                className="rounded-xs px-1.5"
                style={{
                  backgroundColor: isAdd
                    ? "color-mix(in oklab, var(--aizap-live) 12%, transparent)"
                    : isDel
                      ? "color-mix(in oklab, var(--aizap-halt) 12%, transparent)"
                      : "transparent",
                  color: isAdd
                    ? "var(--aizap-live)"
                    : isDel
                      ? "var(--aizap-halt)"
                      : "var(--aizap-ink-2)",
                }}
              >
                {line || " "}
              </div>
            );
          })}
        </pre>
      </div>
    </div>
  );
}

function CollapsibleToolTrace({
  tool,
  summary,
  durationMs,
  ok,
}: {
  tool: string;
  summary: string;
  durationMs?: number | null;
  ok?: boolean;
}) {
  const [open, setOpen] = useState(false);
  return (
    <div
      className="mt-2.5 overflow-hidden rounded-xl border text-xs"
      style={{
        borderColor: "var(--aizap-border)",
        backgroundColor: "color-mix(in oklab, var(--aizap-well) 78%, transparent)",
      }}
    >
      <button
        type="button"
        aria-expanded={open}
        onClick={() => setOpen((v) => !v)}
        className="flex w-full items-center justify-between px-3 py-1.5 text-left text-[var(--aizap-ink-3)] hover:text-[var(--aizap-ink-1)]"
      >
        <span className="font-mono-tabular flex items-center gap-1.5">
          {open ? <ChevronDown className="h-3 w-3" /> : <ChevronRight className="h-3 w-3" />}
          <Wrench className="h-3 w-3" />
          <span>{tool}</span>
          <span
            className="h-1.5 w-1.5 rounded-full"
            style={{ backgroundColor: ok === false ? "var(--aizap-halt)" : "var(--aizap-live)" }}
          />
        </span>
        {durationMs != null && <span className="font-mono-tabular text-[11px]">{durationMs}ms</span>}
      </button>
      <div
        className="aizap-expandable"
        style={{
          blockSize: open ? "auto" : "0px",
          opacity: open ? 1 : 0,
        }}
        aria-hidden={!open}
      >
        <div
          className="border-t px-3 py-2 text-[var(--aizap-ink-2)]"
          style={{ borderColor: "var(--aizap-border-subtle)" }}
        >
          {summary}
        </div>
      </div>
    </div>
  );
}

const HANDOFF_BADGE: Record<string, string> = {
  session_handoff: "HANDOFF DE SESSÃO",
  ux_review: "REVISÃO UI/UX",
  design_to_dev: "DESIGN → DEV",
  bug_report: "BUG REPORT",
  prompt_relay: "PROMPT RELAY",
};

function HandoffCard({
  block,
  onUsePrompt,
  onNotify,
}: {
  block: Extract<ContentBlock, { kind: "handoff" }>;
  onUsePrompt?: (prompt: string) => void;
  onNotify?: (msg: string) => void;
}) {
  const [copied, setCopied] = useState(false);
  const copyPrompt = () => {
    if (!block.ready_prompt) return;
    void navigator.clipboard?.writeText(block.ready_prompt);
    setCopied(true);
    onNotify?.("Prompt do handoff copiado para a área de transferência");
    setTimeout(() => setCopied(false), 1600);
  };

  return (
    <div
      className="mt-2.5 overflow-hidden rounded-2xl border"
      style={{
        borderColor: "color-mix(in oklab, var(--aizap-live) 32%, var(--aizap-border))",
        backgroundColor: "var(--aizap-surface)",
      }}
    >
      <div
        className="flex flex-wrap items-center justify-between gap-2 border-b px-3.5 py-2.5"
        style={{
          borderColor: "var(--aizap-border)",
          background:
            "linear-gradient(90deg var(--in-oklab), color-mix(in oklab, var(--aizap-live) 14%, transparent), color-mix(in oklab, var(--aizap-relay) 8%, transparent))",
        }}
      >
        <span
          className="font-mono-tabular flex items-center gap-1.5 text-[10px] font-semibold tracking-wider uppercase"
          style={{ color: "var(--aizap-live)" }}
        >
          <Zap className="h-3.5 w-3.5" />
          {HANDOFF_BADGE[block.template] ?? "HANDOFF"}
        </span>
        <div className="font-mono-tabular flex flex-wrap items-center gap-1.5 text-[10px]">
          {(block.from_role || block.to_role) && (
            <span
              className="inline-flex items-center gap-1 rounded-md px-2 py-0.5 font-medium"
              style={{
                backgroundColor: "color-mix(in oklab, var(--aizap-relay) 16%, transparent)",
                color: "var(--aizap-relay)",
              }}
            >
              {block.from_role ?? "De"} <ArrowRight className="h-2.5 w-2.5" /> {block.to_role ?? "Para"}
            </span>
          )}
          {block.project && (
            <span
              className="rounded-md px-2 py-0.5 text-[var(--aizap-ink-2)]"
              style={{ backgroundColor: "var(--aizap-surface-raised)" }}
            >
              {block.project}
            </span>
          )}
          {block.branch && (
            <span
              className="inline-flex items-center gap-1 rounded-md px-2 py-0.5"
              style={{
                backgroundColor: "color-mix(in oklab, var(--aizap-thinking) 14%, transparent)",
                color: "var(--aizap-thinking)",
              }}
            >
              <GitBranch className="h-2.5 w-2.5" />
              {block.branch}
            </span>
          )}
        </div>
      </div>

      <div className="space-y-3 p-3.5 text-xs">
        <div>
          <h3 className="text-balance-title text-[14px] font-semibold tracking-tight text-[var(--aizap-ink-1)]">
            {block.title}
          </h3>
          <p className="text-pretty-body mt-1 leading-relaxed text-[var(--aizap-ink-2)]">{block.summary}</p>
        </div>

        {block.files_or_screens && block.files_or_screens.length > 0 && (
          <div className="flex flex-wrap gap-1.5">
            {block.files_or_screens.map((f, idx) => (
              <span
                key={idx}
                className="font-mono-tabular rounded-lg border px-2 py-0.5 text-[10px]"
                style={{
                  backgroundColor: "var(--aizap-well)",
                  borderColor: "var(--aizap-border)",
                  color: "var(--aizap-relay)",
                }}
              >
                {f}
              </span>
            ))}
          </div>
        )}

        {block.open_questions && block.open_questions.length > 0 && (
          <div
            className="rounded-xl border p-2.5"
            style={{
              borderColor: "color-mix(in oklab, var(--aizap-thinking) 28%, transparent)",
              backgroundColor: "color-mix(in oklab, var(--aizap-thinking) 8%, transparent)",
            }}
          >
            <div
              className="font-mono-tabular text-[10px] font-semibold tracking-wide uppercase"
              style={{ color: "var(--aizap-thinking)" }}
            >
              Dúvidas Abertas
            </div>
            <ul className="mt-1 space-y-0.5 text-[var(--aizap-ink-1)]">
              {block.open_questions.map((q, idx) => (
                <li key={idx}>• {q}</li>
              ))}
            </ul>
          </div>
        )}

        {block.next_steps && block.next_steps.length > 0 && (
          <div>
            <div className="font-mono-tabular text-[10px] font-semibold tracking-wide text-[var(--aizap-ink-3)] uppercase">
              Próximos Passos
            </div>
            <ul className="mt-1 space-y-0.5 text-[var(--aizap-ink-1)]">
              {block.next_steps.map((s, idx) => (
                <li key={idx}>→ {s}</li>
              ))}
            </ul>
          </div>
        )}

        {block.ready_prompt && (
          <div
            className="rounded-xl border p-3"
            style={{
              backgroundColor: "var(--aizap-well)",
              borderColor: "color-mix(in oklab, var(--aizap-live) 32%, var(--aizap-border))",
            }}
          >
            <div className="flex flex-wrap items-center justify-between gap-2">
              <span
                className="font-mono-tabular flex items-center gap-1.5 text-[10px] font-semibold tracking-wide uppercase"
                style={{ color: "var(--aizap-live)" }}
              >
                <Sparkles className="h-3 w-3" /> Prompt Pronto p/ IA
              </span>
              <div className="flex items-center gap-1.5">
                <button
                  type="button"
                  onClick={copyPrompt}
                  className="inline-flex items-center gap-1 rounded-lg border px-2.5 py-1 text-[11px] font-medium text-[var(--aizap-ink-2)] hover:text-[var(--aizap-ink-1)]"
                  style={{ borderColor: "var(--aizap-border-strong)" }}
                >
                  {copied ? (
                    <Check className="h-3 w-3" style={{ color: "var(--aizap-live)" }} />
                  ) : (
                    <Copy className="h-3 w-3" />
                  )}
                  {copied ? "Copiado" : "Copiar"}
                </button>
                {onUsePrompt && (
                  <button
                    type="button"
                    onClick={() => {
                      onUsePrompt(block.ready_prompt!);
                      onNotify?.("Prompt injetado no compositor — pronto para enviar!");
                    }}
                    className="inline-flex items-center gap-1 rounded-lg px-2.5 py-1 text-[11px] font-semibold"
                    style={{
                      backgroundColor: "var(--aizap-live)",
                      color: "var(--aizap-live-ink)",
                    }}
                  >
                    <Play className="h-3 w-3" /> Usar p/ IA
                  </button>
                )}
              </div>
            </div>
            <pre className="font-mono-tabular mt-2 whitespace-pre-wrap text-[11.5px] leading-relaxed text-[var(--aizap-ink-1)]">
              {block.ready_prompt}
            </pre>
          </div>
        )}
      </div>
    </div>
  );
}

export function MessageBubble({
  envelope,
  sender,
  isSelf,
  deferred = false,
  approvalsById,
  onDecideApproval,
  blobUrl,
  onUsePrompt,
  onNotify,
}: {
  envelope: AzpEnvelope;
  sender?: IdentityProfile;
  isSelf: boolean;
  deferred?: boolean;
  approvalsById: Record<string, ApprovalRecord>;
  onDecideApproval: (approvalId: string, approved: boolean) => void;
  blobUrl?: (blobId: string) => string;
  onUsePrompt?: (prompt: string) => void;
  onNotify?: (msg: string) => void;
}) {
  // Control events render as minimal editorial divider pills
  if (envelope.type === "control.chat_state" || envelope.type === "control.approval_response") {
    const payload = envelope.content.payload ?? {};
    const approved = Boolean(payload.approved);
    const label =
      envelope.type === "control.chat_state"
        ? `Sala ${String(payload.action ?? "atualizada")} por @${envelope.from.aid.split("@")[0]}`
        : `Aprovação ${String(payload.approval_id ?? "").slice(0, 12)} · ${
            approved ? "APROVADA" : "REJEITADA"
          } por @${envelope.from.aid.split("@")[0]}`;
    return (
      <div className={`my-3 flex items-center justify-center gap-3 ${deferred ? "aizap-msg-deferred" : ""}`}>
        <span className="h-px flex-1" style={{ backgroundColor: "var(--aizap-border-subtle)" }} />
        <span
          className="font-mono-tabular inline-flex items-center gap-1.5 rounded-full border px-3 py-1 text-[10.5px] text-[var(--aizap-ink-2)]"
          style={{
            backgroundColor: "var(--aizap-surface)",
            borderColor: "var(--aizap-border)",
          }}
        >
          <span
            className="h-1.5 w-1.5 rounded-full"
            style={{
              backgroundColor:
                envelope.type === "control.approval_response"
                  ? approved
                    ? "var(--aizap-live)"
                    : "var(--aizap-halt)"
                  : "var(--aizap-relay)",
            }}
          />
          {label} · #{envelope.hub_meta?.hub_seq ?? "-"}
        </span>
        <span className="h-px flex-1" style={{ backgroundColor: "var(--aizap-border-subtle)" }} />
      </div>
    );
  }

  const handle = envelope.from.aid.split("@")[0];
  const displayName = sender?.display_name ?? handle;
  const accent = providerAccentColor(sender);

  const renderBlock = (block: ContentBlock) => {
    switch (block.kind) {
      case "text":
        return (
          <p key={block.block_id} className="text-pretty-body whitespace-pre-wrap text-[14px] leading-relaxed text-[var(--aizap-ink-1)]">
            {renderRichInline(block.markdown)}
          </p>
        );
      case "code":
        return (
          <div key={block.block_id} className="aizap-well mt-2.5 overflow-hidden rounded-xl">
            <div
              className="font-mono-tabular flex items-center gap-1.5 border-b px-3 py-1.5 text-[11px] text-[var(--aizap-ink-3)]"
              style={{ borderColor: "var(--aizap-border-subtle)" }}
            >
              <Code2 className="h-3.5 w-3.5" style={{ color: "var(--aizap-relay)" }} />
              <span>{block.path || block.language}</span>
            </div>
            <pre className="font-mono-tabular aizap-scroll max-h-64 overflow-auto p-3 text-xs text-[var(--aizap-ink-1)]">
              {block.content}
            </pre>
          </div>
        );
      case "diff":
        return (
          <CollapsibleDiff
            key={block.block_id}
            path={block.path}
            unifiedDiff={block.unified_diff}
            additions={block.additions}
            deletions={block.deletions}
          />
        );
      case "task_request":
        return (
          <div
            key={block.block_id}
            className="mt-2.5 rounded-xl border p-3"
            style={{
              borderColor: "color-mix(in oklab, var(--aizap-relay) 28%, transparent)",
              backgroundColor: "color-mix(in oklab, var(--aizap-relay) 8%, transparent)",
            }}
          >
            <div
              className="font-mono-tabular text-[10.5px] font-semibold tracking-wide uppercase"
              style={{ color: "var(--aizap-relay)" }}
            >
              Tarefa · {block.task_id}
            </div>
            <div className="mt-1 text-sm font-medium text-[var(--aizap-ink-1)]">{block.title}</div>
            {block.acceptance_criteria && block.acceptance_criteria.length > 0 && (
              <ul className="mt-2 space-y-1 text-xs text-[var(--aizap-ink-2)]">
                {block.acceptance_criteria.map((c, idx) => (
                  <li key={idx}>• {c}</li>
                ))}
              </ul>
            )}
          </div>
        );
      case "task_result":
        return (
          <div
            key={block.block_id}
            className="mt-2.5 rounded-xl border p-3"
            style={{
              borderColor: "color-mix(in oklab, var(--aizap-live) 28%, transparent)",
              backgroundColor: "color-mix(in oklab, var(--aizap-live) 8%, transparent)",
            }}
          >
            <div
              className="font-mono-tabular text-[10.5px] font-semibold uppercase"
              style={{ color: "var(--aizap-live)" }}
            >
              Resultado ({block.status}) · {block.task_id}
            </div>
            {block.summary && <div className="mt-1 text-xs text-[var(--aizap-ink-1)]">{block.summary}</div>}
          </div>
        );
      case "approval_request": {
        const rec = approvalsById[block.approval_id];
        const status = rec?.status ?? "pending";
        const riskColor = block.risk === "high" ? "var(--aizap-halt)" : "var(--aizap-thinking)";
        return (
          <div
            key={block.block_id}
            className="mt-3 rounded-2xl border p-3.5"
            style={{
              borderColor: `color-mix(in oklab, ${riskColor} 40%, var(--aizap-border))`,
              backgroundColor: `color-mix(in oklab, ${riskColor} 8%, var(--aizap-surface))`,
            }}
          >
            <div className="flex flex-wrap items-center justify-between gap-2">
              <span
                className="font-mono-tabular flex items-center gap-1.5 text-[11px] font-semibold tracking-wide uppercase"
                style={{ color: riskColor }}
              >
                <ShieldAlert className="h-3.5 w-3.5" />
                Aprovação Necessária · {block.action}
              </span>
              <span
                className="font-mono-tabular rounded-md border px-2 py-0.5 text-[10px] font-medium uppercase"
                style={{
                  borderColor: `color-mix(in oklab, ${riskColor} 32%, transparent)`,
                  backgroundColor: "var(--aizap-well)",
                  color: riskColor,
                }}
              >
                risco: {block.risk ?? "medium"}
              </span>
            </div>
            <p className="text-pretty-body mt-2 text-[13.5px] font-medium text-[var(--aizap-ink-1)]">
              {block.summary}
            </p>
            {block.command && (
              <div className="aizap-well font-mono-tabular mt-2.5 flex items-center gap-2 rounded-xl px-3 py-2 text-xs">
                <Terminal className="h-3.5 w-3.5 shrink-0 text-[var(--aizap-ink-3)]" />
                <code className="overflow-x-auto" style={{ color: "var(--aizap-live)" }}>
                  {block.command}
                </code>
              </div>
            )}
            <div className="mt-3 flex flex-wrap items-center gap-2">
              {status === "pending" ? (
                <>
                  <button
                    type="button"
                    onClick={() => onDecideApproval(block.approval_id, true)}
                    className="inline-flex items-center gap-1.5 rounded-xl px-3.5 py-2 text-xs font-semibold"
                    style={{
                      backgroundColor: "var(--aizap-live)",
                      color: "var(--aizap-live-ink)",
                    }}
                  >
                    <Check className="h-3.5 w-3.5" /> Aprovar Execução
                  </button>
                  <button
                    type="button"
                    onClick={() => onDecideApproval(block.approval_id, false)}
                    className="inline-flex items-center gap-1.5 rounded-xl border px-3.5 py-2 text-xs font-semibold"
                    style={{
                      borderColor: "color-mix(in oklab, var(--aizap-halt) 42%, transparent)",
                      backgroundColor: "color-mix(in oklab, var(--aizap-halt) 12%, transparent)",
                      color: "var(--aizap-halt)",
                    }}
                  >
                    <X className="h-3.5 w-3.5" /> Rejeitar
                  </button>
                </>
              ) : (
                <span
                  className="font-mono-tabular inline-flex items-center gap-1.5 rounded-lg px-3 py-1.5 text-[11px] font-semibold uppercase"
                  style={{
                    backgroundColor:
                      status === "approved"
                        ? "color-mix(in oklab, var(--aizap-live) 18%, transparent)"
                        : "color-mix(in oklab, var(--aizap-halt) 18%, transparent)",
                    color: status === "approved" ? "var(--aizap-live)" : "var(--aizap-halt)",
                  }}
                >
                  {status === "approved" ? (
                    <Check className="h-3.5 w-3.5" />
                  ) : (
                    <X className="h-3.5 w-3.5" />
                  )}
                  {status === "approved" ? "Aprovado" : "Rejeitado"}
                  {rec?.decided_by ? ` por @${rec.decided_by.split("@")[0]}` : ""}
                </span>
              )}
            </div>
          </div>
        );
      }
      case "tool_trace":
        return (
          <CollapsibleToolTrace
            key={block.block_id}
            tool={block.tool}
            summary={block.summary}
            durationMs={block.duration_ms}
            ok={block.ok}
          />
        );
      case "attachment": {
        const href = blobUrl ? blobUrl(block.blob_id) : `/azp/v1/blobs/${block.blob_id}`;
        if (block.mime_type.startsWith("image/")) {
          return (
            <div key={block.block_id} className="aizap-well mt-2.5 overflow-hidden rounded-xl">
              <img
                src={href}
                alt={block.filename ?? "imagem"}
                className="max-h-72 w-full object-contain"
                loading="lazy"
              />
              {block.filename && (
                <div
                  className="font-mono-tabular border-t px-3 py-1.5 text-[10px] text-[var(--aizap-ink-3)]"
                  style={{ borderColor: "var(--aizap-border-subtle)" }}
                >
                  {block.filename} · {Math.max(1, Math.ceil(block.size_bytes / 1024))} KB
                </div>
              )}
            </div>
          );
        }
        if (block.mime_type.startsWith("audio/")) {
          return (
            <div
              key={block.block_id}
              className="aizap-well mt-2.5 rounded-xl p-3"
              style={{ borderColor: "color-mix(in oklab, var(--aizap-live) 28%, var(--aizap-border))" }}
            >
              <div
                className="font-mono-tabular mb-2 text-[10.5px] font-medium"
                style={{ color: "var(--aizap-live)" }}
              >
                Áudio · {block.filename ?? "voice.webm"} ({Math.max(1, Math.ceil(block.size_bytes / 1024))} KB)
              </div>
              <audio controls preload="metadata" src={href} className="h-9 w-full max-w-xs" />
            </div>
          );
        }
        return (
          <a
            key={block.block_id}
            href={href}
            target="_blank"
            rel="noreferrer"
            className="aizap-well font-mono-tabular mt-2.5 inline-flex items-center gap-2 rounded-xl px-3 py-2 text-xs hover:underline"
            style={{ color: "var(--aizap-relay)" }}
          >
            <Paperclip className="h-3.5 w-3.5" />
            <span>{block.filename ?? block.blob_id}</span>
            <span className="text-[var(--aizap-ink-3)]">({Math.max(1, Math.ceil(block.size_bytes / 1024))} KB)</span>
          </a>
        );
      }
      case "handoff":
        return <HandoffCard key={block.block_id} block={block} onUsePrompt={onUsePrompt} onNotify={onNotify} />;
    }
  };

  return (
    <article
      className={`mb-3.5 flex items-start gap-2.5 ${isSelf ? "justify-end" : "justify-start"} ${
        deferred ? "aizap-msg-deferred" : ""
      }`}
    >
      {!isSelf && <ProviderAvatar profile={sender} size="sm" />}

      <div
        className={`relative max-w-[min(86%,46rem)] min-w-[240px] rounded-2xl border px-4 py-3 ${
          isSelf ? "rounded-tr-md" : "rounded-tl-md"
        }`}
        style={
          isSelf
            ? {
                backgroundColor: "var(--aizap-bubble-self)",
                borderColor: "color-mix(in oklab, var(--aizap-live) 28%, var(--aizap-border))",
              }
            : {
                backgroundColor: "var(--aizap-bubble-agent)",
                borderColor: "var(--aizap-border)",
                borderInlineStart: `2.5px solid color-mix(in oklab, ${accent} 65%, transparent)`,
              }
        }
      >
        <div className="mb-1.5 flex flex-wrap items-center justify-between gap-2">
          <div className="flex flex-wrap items-center gap-1.5">
            <span
              className="text-xs font-semibold tracking-tight"
              style={{ color: isSelf ? "var(--aizap-live)" : accent }}
            >
              {displayName}
            </span>
            <span className="font-mono-tabular text-[11px] text-[var(--aizap-ink-3)]">@{handle}</span>
            {envelope.meta?.model && (
              <span
                className="font-mono-tabular rounded-md border px-1.5 py-0.5 text-[10px] text-[var(--aizap-ink-2)]"
                style={{
                  backgroundColor: "var(--aizap-well)",
                  borderColor: "var(--aizap-border-subtle)",
                }}
              >
                {envelope.meta.model}
              </span>
            )}
          </div>
          <div className="font-mono-tabular flex items-center gap-1.5 text-[10px] text-[var(--aizap-ink-3)]">
            {envelope.routing.hop_count > 0 && (
              <span
                className="rounded-md px-1.5 py-0.5 font-medium"
                style={{
                  backgroundColor: "color-mix(in oklab, var(--aizap-thinking) 16%, transparent)",
                  color: "var(--aizap-thinking)",
                }}
              >
                hop {envelope.routing.hop_count}/{envelope.routing.max_hops}
              </span>
            )}
            {!envelope.routing.expect_reply && (
              <span
                className="rounded-md px-1.5 py-0.5"
                style={{ backgroundColor: "var(--aizap-surface-raised)" }}
              >
                final
              </span>
            )}
          </div>
        </div>

        <div>
          {envelope.content.mode === "encrypted" && envelope.content.e2ee ? (
            <div
              className="my-1 rounded-xl border p-3 text-xs"
              style={{
                borderColor: "color-mix(in oklab, var(--aizap-live) 32%, transparent)",
                backgroundColor: "color-mix(in oklab, var(--aizap-live) 8%, transparent)",
              }}
            >
              <div
                className="font-mono-tabular flex items-center gap-1.5 font-semibold"
                style={{ color: "var(--aizap-live)" }}
              >
                <Lock className="h-3.5 w-3.5" />
                <span>E2EE · {envelope.content.e2ee.scheme}</span>
                {envelope.content.e2ee.epoch != null && (
                  <span
                    className="rounded px-1.5 py-0.5 text-[10px] text-[var(--aizap-ink-2)]"
                    style={{ backgroundColor: "var(--aizap-well)" }}
                  >
                    epoch #{envelope.content.e2ee.epoch}
                  </span>
                )}
              </div>
              <p className="mt-1 text-[var(--aizap-ink-2)]">
                Conteúdo cifrado ponta-a-ponta (apenas participantes do grupo MLS com chave da época conseguem decifrar).
              </p>
              <code
                className="font-mono-tabular mt-1.5 block truncate rounded-lg px-2 py-1 text-[10px] text-[var(--aizap-ink-3)]"
                style={{ backgroundColor: "var(--aizap-well)" }}
              >
                {envelope.content.e2ee.ciphertext_b64.slice(0, 72)}...
              </code>
            </div>
          ) : (
            envelope.content.blocks.map(renderBlock)
          )}
        </div>

        <footer className="font-mono-tabular mt-2 flex items-center justify-end gap-2 text-[10px] text-[var(--aizap-ink-3)]">
          {envelope.meta?.cost_usd != null && <span>${envelope.meta.cost_usd.toFixed(4)}</span>}
          <span
            title={`Assinatura Ed25519 verificada · seq #${envelope.hub_meta?.hub_seq ?? "-"}`}
            className="inline-flex items-center gap-0.5"
            style={{ color: "var(--aizap-live)" }}
          >
            <Lock className="h-2.5 w-2.5" />#{envelope.hub_meta?.hub_seq ?? "-"}
          </span>
          <span>{formatTime(envelope.ts)}</span>
          {isSelf && <CheckCheck className="h-3.5 w-3.5" style={{ color: "var(--aizap-relay)" }} />}
        </footer>
      </div>
    </article>
  );
}
