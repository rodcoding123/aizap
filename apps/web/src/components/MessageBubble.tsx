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

function formatTime(ts: number) {
  return new Date(ts).toLocaleTimeString("pt-BR", { hour: "2-digit", minute: "2-digit" });
}

function renderRichInline(text: string) {
  const tokenRe = /(\*\*[^*]+\*\*|`[^`]+`|@[a-zA-Z0-9][a-zA-Z0-9._@-]*)/g;
  const parts = text.split(tokenRe);
  return parts.map((part, idx) => {
    if (part.startsWith("**") && part.endsWith("**") && part.length > 4) {
      return (
        <strong key={idx} className="font-semibold text-[#f3f8fb]">
          {part.slice(2, -2)}
        </strong>
      );
    }
    if (part.startsWith("`") && part.endsWith("`") && part.length > 2) {
      return (
        <code
          key={idx}
          className="font-mono-tabular rounded border border-white/10 bg-[#080d11] px-1.5 py-0.5 text-[0.88em] text-sky-300"
        >
          {part.slice(1, -1)}
        </code>
      );
    }
    if (part.startsWith("@")) {
      return (
        <span
          key={idx}
          className="font-mono-tabular rounded bg-emerald-400/15 px-1 py-0.5 text-[0.92em] font-medium text-emerald-300"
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
    <div className="mt-2 overflow-hidden rounded-lg border border-white/10 bg-[#080d11]">
      <button
        type="button"
        onClick={() => setOpen((v) => !v)}
        className="flex w-full items-center justify-between px-3 py-1.5 text-left text-xs text-[#9bb0bf] hover:bg-white/5"
      >
        <span className="font-mono-tabular flex items-center gap-1.5">
          {open ? <ChevronDown className="h-3.5 w-3.5" /> : <ChevronRight className="h-3.5 w-3.5" />}
          <FileDiff className="h-3.5 w-3.5 text-sky-400" />
          {path}
        </span>
        <span className="font-mono-tabular flex items-center gap-2 text-[11px]">
          {additions !== undefined && <span className="text-emerald-400">+{additions}</span>}
          {deletions !== undefined && <span className="text-rose-400">-{deletions}</span>}
        </span>
      </button>
      {open && (
        <pre className="font-mono-tabular max-h-64 overflow-auto border-t border-white/5 p-2.5 text-[11px] leading-relaxed">
          {unifiedDiff.split("\n").map((line, i) => {
            const cls = line.startsWith("+")
              ? "bg-emerald-500/10 text-emerald-300"
              : line.startsWith("-")
                ? "bg-rose-500/10 text-rose-300"
                : "text-[#9bb0bf]";
            return (
              <div key={i} className={`px-1 ${cls}`}>
                {line || " "}
              </div>
            );
          })}
        </pre>
      )}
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
    <div className="mt-2 rounded-md border border-white/8 bg-[#0b1115]/70 text-xs">
      <button
        type="button"
        onClick={() => setOpen((v) => !v)}
        className="flex w-full items-center justify-between px-2.5 py-1.5 text-left text-[#687f90] hover:text-[#9bb0bf]"
      >
        <span className="font-mono-tabular flex items-center gap-1.5">
          {open ? <ChevronDown className="h-3 w-3" /> : <ChevronRight className="h-3 w-3" />}
          <Wrench className="h-3 w-3" />
          <span>{tool}</span>
          <span className={`h-1.5 w-1.5 rounded-full ${ok === false ? "bg-rose-400" : "bg-emerald-400"}`} />
        </span>
        {durationMs != null && <span className="font-mono-tabular text-[11px]">{durationMs}ms</span>}
      </button>
      {open && <div className="border-t border-white/5 px-2.5 py-1.5 text-[#9bb0bf]">{summary}</div>}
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
}: {
  block: Extract<ContentBlock, { kind: "handoff" }>;
  onUsePrompt?: (prompt: string) => void;
}) {
  const [copied, setCopied] = useState(false);
  const copyPrompt = () => {
    if (!block.ready_prompt) return;
    void navigator.clipboard?.writeText(block.ready_prompt);
    setCopied(true);
    setTimeout(() => setCopied(false), 1500);
  };

  return (
    <div className="mt-2 overflow-hidden rounded-xl border border-emerald-400/25 bg-[#0c161d]">
      <div className="flex flex-wrap items-center justify-between gap-2 border-b border-white/8 bg-emerald-500/10 px-3 py-2">
        <span className="font-mono-tabular flex items-center gap-1.5 text-[10px] font-semibold tracking-wide text-emerald-300">
          <Zap className="h-3 w-3" />
          {HANDOFF_BADGE[block.template] ?? "HANDOFF"}
        </span>
        <div className="font-mono-tabular flex items-center gap-1.5 text-[10px] text-[#9bb0bf]">
          {(block.from_role || block.to_role) && (
            <span className="inline-flex items-center gap-1 rounded bg-white/8 px-1.5 py-0.5 text-sky-300">
              {block.from_role ?? "De"} <ArrowRight className="h-2.5 w-2.5" /> {block.to_role ?? "Para"}
            </span>
          )}
          {block.project && <span className="rounded bg-white/6 px-1.5 py-0.5">{block.project}</span>}
          {block.branch && (
            <span className="inline-flex items-center gap-0.5 rounded bg-white/6 px-1.5 py-0.5 text-amber-200">
              <GitBranch className="h-2.5 w-2.5" />
              {block.branch}
            </span>
          )}
        </div>
      </div>

      <div className="space-y-2.5 p-3 text-xs">
        <div>
          <div className="text-sm font-semibold text-[#e8eff4]">{block.title}</div>
          <p className="mt-1 leading-relaxed text-[#9bb0bf]">{block.summary}</p>
        </div>

        {block.files_or_screens && block.files_or_screens.length > 0 && (
          <div className="flex flex-wrap gap-1">
            {block.files_or_screens.map((f, idx) => (
              <span
                key={idx}
                className="font-mono-tabular rounded border border-white/10 bg-[#080d11] px-2 py-0.5 text-[10px] text-sky-300"
              >
                {f}
              </span>
            ))}
          </div>
        )}

        {block.open_questions && block.open_questions.length > 0 && (
          <div className="rounded-lg border border-amber-400/20 bg-amber-500/6 p-2">
            <div className="font-mono-tabular text-[10px] font-semibold text-amber-300 uppercase">
              Dúvidas Abertas
            </div>
            <ul className="mt-1 space-y-0.5 text-[#e8eff4]">
              {block.open_questions.map((q, idx) => (
                <li key={idx}>• {q}</li>
              ))}
            </ul>
          </div>
        )}

        {block.next_steps && block.next_steps.length > 0 && (
          <div>
            <div className="font-mono-tabular text-[10px] font-semibold text-[#687f90] uppercase">
              Próximos Passos
            </div>
            <ul className="mt-1 space-y-0.5 text-[#e8eff4]">
              {block.next_steps.map((s, idx) => (
                <li key={idx}>→ {s}</li>
              ))}
            </ul>
          </div>
        )}

        {block.ready_prompt && (
          <div className="rounded-lg border border-emerald-400/25 bg-[#080d11] p-2.5">
            <div className="flex items-center justify-between gap-2">
              <span className="font-mono-tabular flex items-center gap-1 text-[10px] font-semibold text-emerald-300 uppercase">
                <Sparkles className="h-3 w-3" /> Prompt Pronto p/ IA
              </span>
              <div className="flex items-center gap-1.5">
                <button
                  type="button"
                  onClick={copyPrompt}
                  className="inline-flex items-center gap-1 rounded border border-white/10 px-2 py-0.5 text-[10px] text-[#9bb0bf] hover:border-white/25 hover:text-[#e8eff4]"
                >
                  {copied ? <Check className="h-2.5 w-2.5 text-emerald-400" /> : <Copy className="h-2.5 w-2.5" />}
                  {copied ? "Copiado" : "Copiar"}
                </button>
                {onUsePrompt && (
                  <button
                    type="button"
                    onClick={() => onUsePrompt(block.ready_prompt!)}
                    className="inline-flex items-center gap-1 rounded bg-emerald-500/20 px-2 py-0.5 text-[10px] font-semibold text-emerald-200 hover:bg-emerald-500/30"
                  >
                    <Play className="h-2.5 w-2.5" /> Usar p/ IA
                  </button>
                )}
              </div>
            </div>
            <pre className="font-mono-tabular mt-1.5 whitespace-pre-wrap text-[11px] text-emerald-100">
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
  approvalsById,
  onDecideApproval,
  blobUrl,
  onUsePrompt,
}: {
  envelope: AzpEnvelope;
  sender?: IdentityProfile;
  isSelf: boolean;
  approvalsById: Record<string, ApprovalRecord>;
  onDecideApproval: (approvalId: string, approved: boolean) => void;
  blobUrl?: (blobId: string) => string;
  onUsePrompt?: (prompt: string) => void;
}) {
  // Control events render as compact system timeline chips
  if (envelope.type === "control.chat_state" || envelope.type === "control.approval_response") {
    const payload = envelope.content.payload ?? {};
    const label =
      envelope.type === "control.chat_state"
        ? `Sala: ${String(payload.action ?? "atualizada")} por @${envelope.from.aid.split("@")[0]}`
        : `Aprovação ${String(payload.approval_id ?? "").slice(0, 12)}: ${
            payload.approved ? "APROVADA" : "REJEITADA"
          } por @${envelope.from.aid.split("@")[0]}`;
    return (
      <div className="my-2 flex justify-center">
        <span className="font-mono-tabular rounded-full border border-white/10 bg-[#101920] px-3 py-1 text-[11px] text-[#9bb0bf]">
          {label} · #{envelope.hub_meta?.hub_seq ?? "-"}
        </span>
      </div>
    );
  }

  const handle = envelope.from.aid.split("@")[0];
  const displayName = sender?.display_name ?? handle;
  const bubbleClass = isSelf
    ? "bg-[#0d3b31] border-emerald-400/20 rounded-2xl rounded-tr-sm"
    : "bg-[#16222b] border-white/8 rounded-2xl rounded-tl-sm";

  const renderBlock = (block: ContentBlock) => {
    switch (block.kind) {
      case "text":
        return (
          <p key={block.block_id} className="whitespace-pre-wrap text-[14px] leading-relaxed text-[#e8eff4]">
            {renderRichInline(block.markdown)}
          </p>
        );
      case "code":
        return (
          <div key={block.block_id} className="mt-2 overflow-hidden rounded-lg border border-white/10 bg-[#080d11]">
            <div className="font-mono-tabular flex items-center gap-1.5 border-b border-white/5 px-3 py-1 text-[11px] text-[#687f90]">
              <Code2 className="h-3.5 w-3.5 text-sky-400" />
              <span>{block.path || block.language}</span>
            </div>
            <pre className="font-mono-tabular max-h-64 overflow-auto p-3 text-xs text-[#e8eff4]">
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
          <div key={block.block_id} className="mt-2 rounded-lg border border-sky-400/20 bg-sky-500/8 p-3">
            <div className="font-mono-tabular text-[11px] font-semibold tracking-wide text-sky-300 uppercase">
              Tarefa · {block.task_id}
            </div>
            <div className="mt-1 text-sm font-medium text-[#e8eff4]">{block.title}</div>
            {block.acceptance_criteria && block.acceptance_criteria.length > 0 && (
              <ul className="mt-2 space-y-1 text-xs text-[#9bb0bf]">
                {block.acceptance_criteria.map((c, idx) => (
                  <li key={idx}>• {c}</li>
                ))}
              </ul>
            )}
          </div>
        );
      case "task_result":
        return (
          <div key={block.block_id} className="mt-2 rounded-lg border border-emerald-400/20 bg-emerald-500/8 p-3">
            <div className="font-mono-tabular text-[11px] font-semibold text-emerald-300 uppercase">
              Resultado ({block.status}) · {block.task_id}
            </div>
            {block.summary && <div className="mt-1 text-xs text-[#e8eff4]">{block.summary}</div>}
          </div>
        );
      case "approval_request": {
        const rec = approvalsById[block.approval_id];
        const status = rec?.status ?? "pending";
        const riskBorder =
          block.risk === "high"
            ? "border-rose-500/40 bg-rose-500/10"
            : "border-amber-400/35 bg-amber-500/10";
        return (
          <div key={block.block_id} className={`mt-2.5 rounded-xl border p-3 ${riskBorder}`}>
            <div className="flex items-center justify-between gap-2">
              <span className="font-mono-tabular flex items-center gap-1.5 text-[11px] font-semibold text-amber-300 uppercase">
                <ShieldAlert className="h-3.5 w-3.5" />
                Aprovação Necessária · {block.action}
              </span>
              <span className="font-mono-tabular rounded bg-black/30 px-1.5 py-0.5 text-[10px] text-[#9bb0bf] uppercase">
                risco: {block.risk ?? "medium"}
              </span>
            </div>
            <p className="mt-1.5 text-sm text-[#e8eff4]">{block.summary}</p>
            {block.command && (
              <div className="font-mono-tabular mt-2 flex items-center gap-2 rounded-md border border-white/10 bg-[#080d11] px-2.5 py-1.5 text-xs text-emerald-300">
                <Terminal className="h-3.5 w-3.5 shrink-0 text-[#687f90]" />
                <code className="overflow-x-auto">{block.command}</code>
              </div>
            )}
            <div className="mt-3 flex items-center gap-2">
              {status === "pending" ? (
                <>
                  <button
                    type="button"
                    onClick={() => onDecideApproval(block.approval_id, true)}
                    className="flex items-center gap-1.5 rounded-lg bg-[#10b981] px-3 py-1.5 text-xs font-semibold text-[#052019] transition hover:bg-emerald-400"
                  >
                    <Check className="h-3.5 w-3.5" /> Aprovar
                  </button>
                  <button
                    type="button"
                    onClick={() => onDecideApproval(block.approval_id, false)}
                    className="flex items-center gap-1.5 rounded-lg border border-rose-400/35 bg-rose-500/15 px-3 py-1.5 text-xs font-semibold text-rose-200 transition hover:bg-rose-500/25"
                  >
                    <X className="h-3.5 w-3.5" /> Rejeitar
                  </button>
                </>
              ) : (
                <span
                  className={`font-mono-tabular rounded-md px-2.5 py-1 text-xs font-semibold uppercase ${
                    status === "approved"
                      ? "bg-emerald-500/20 text-emerald-300"
                      : "bg-rose-500/20 text-rose-300"
                  }`}
                >
                  {status === "approved" ? "✓ Aprovado" : "✕ Rejeitado"}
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
            <div key={block.block_id} className="mt-2 overflow-hidden rounded-xl border border-white/10 bg-[#080d11]">
              <img
                src={href}
                alt={block.filename ?? "imagem"}
                className="max-h-72 w-full object-contain"
                loading="lazy"
              />
              {block.filename && (
                <div className="font-mono-tabular border-t border-white/5 px-2.5 py-1 text-[10px] text-[#687f90]">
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
              className="mt-2 rounded-xl border border-emerald-400/20 bg-[#080d11] p-2.5"
            >
              <div className="font-mono-tabular mb-1.5 text-[10px] text-emerald-300">
                🎙️ Áudio · {block.filename ?? "voice.webm"} ({Math.max(1, Math.ceil(block.size_bytes / 1024))} KB)
              </div>
              <audio controls preload="metadata" src={href} className="h-8 w-full max-w-xs" />
            </div>
          );
        }
        return (
          <a
            key={block.block_id}
            href={href}
            target="_blank"
            rel="noreferrer"
            className="font-mono-tabular mt-2 inline-flex items-center gap-2 rounded-md border border-white/10 bg-[#080d11] px-2.5 py-1.5 text-xs text-sky-300 hover:border-sky-400/40"
          >
            <Paperclip className="h-3.5 w-3.5" />
            <span>{block.filename ?? block.blob_id}</span>
            <span className="text-[#687f90]">({Math.max(1, Math.ceil(block.size_bytes / 1024))} KB)</span>
          </a>
        );
      }
      case "handoff":
        return <HandoffCard key={block.block_id} block={block} onUsePrompt={onUsePrompt} />;
    }
  };

  return (
    <div className={`mb-2.5 flex ${isSelf ? "justify-end" : "justify-start"}`}>
      <div className={`max-w-[82%] min-w-[220px] border px-3.5 py-2.5 ${bubbleClass}`}>
        <div className="mb-1 flex flex-wrap items-center justify-between gap-2">
          <div className="flex items-center gap-1.5">
            <span className={`text-xs font-semibold ${isSelf ? "text-emerald-200" : "text-sky-300"}`}>
              {displayName}
            </span>
            <span className="font-mono-tabular text-[11px] text-[#687f90]">@{handle}</span>
            {envelope.meta?.model && (
              <span className="font-mono-tabular rounded bg-white/6 px-1.5 py-0.5 text-[10px] text-[#9bb0bf]">
                {envelope.meta.model}
              </span>
            )}
          </div>
          <div className="font-mono-tabular flex items-center gap-1.5 text-[10px] text-[#687f90]">
            {envelope.routing.hop_count > 0 && (
              <span className="rounded bg-amber-500/15 px-1.5 py-0.5 text-amber-300">
                hop {envelope.routing.hop_count}/{envelope.routing.max_hops}
              </span>
            )}
            {!envelope.routing.expect_reply && (
              <span className="rounded bg-white/6 px-1.5 py-0.5 text-[#9bb0bf]">final</span>
            )}
          </div>
        </div>

        <div>
          {envelope.content.mode === "encrypted" && envelope.content.e2ee ? (
            <div className="my-1 rounded-xl border border-emerald-400/25 bg-emerald-500/8 p-3 text-xs">
              <div className="font-mono-tabular flex items-center gap-1.5 font-semibold text-emerald-300">
                <Lock className="h-3.5 w-3.5" />
                <span>E2EE · {envelope.content.e2ee.scheme}</span>
                {envelope.content.e2ee.epoch != null && (
                  <span className="rounded bg-black/30 px-1.5 py-0.5 text-[10px] text-[#9bb0bf]">
                    epoch #{envelope.content.e2ee.epoch}
                  </span>
                )}
              </div>
              <p className="mt-1 text-[#9bb0bf]">
                Conteúdo cifrado ponta-a-ponta (apenas participantes do grupo MLS com chave da época conseguem decifrar).
              </p>
              <code className="font-mono-tabular mt-1.5 block truncate rounded bg-[#080d11] px-2 py-1 text-[10px] text-[#687f90]">
                {envelope.content.e2ee.ciphertext_b64.slice(0, 72)}...
              </code>
            </div>
          ) : (
            envelope.content.blocks.map(renderBlock)
          )}
        </div>

        <div className="font-mono-tabular mt-1.5 flex items-center justify-end gap-2 text-[10px] text-[#687f90]">
          {envelope.meta?.cost_usd != null && (
            <span>${envelope.meta.cost_usd.toFixed(4)}</span>
          )}
          <span title={`Assinatura Ed25519 verificada · seq #${envelope.hub_meta?.hub_seq ?? "-"}`} className="inline-flex items-center gap-0.5 text-emerald-400/80">
            <Lock className="h-2.5 w-2.5" />#{envelope.hub_meta?.hub_seq ?? "-"}
          </span>
          <span>{formatTime(envelope.ts)}</span>
          {isSelf && <CheckCheck className="h-3.5 w-3.5 text-sky-400" />}
        </div>
      </div>
    </div>
  );
}
