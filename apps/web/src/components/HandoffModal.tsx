import { useEffect, useState } from "react";
import type { HandoffTemplate } from "@aizap/protocol";
import { ArrowRight, Sparkles, Zap } from "lucide-react";
import { NativeDialog } from "./NativeDialog";

const TEMPLATES: Array<{
  id: HandoffTemplate;
  label: string;
  desc: string;
  fromRole: string;
  toRole: string;
  placeholderTitle: string;
  placeholderPrompt: string;
}> = [
  {
    id: "session_handoff",
    label: "Handoff de Sessão",
    desc: "Passagem completa de contexto Dev ↔ UI/UX",
    fromRole: "Dev",
    toRole: "UI/UX",
    placeholderTitle: "Ex: Fluxo de Auth + Tela de Contatos",
    placeholderPrompt: "Revise os componentes alterados e sugira ajustes de UX, estados vazios e mobile.",
  },
  {
    id: "ux_review",
    label: "Revisão UI/UX",
    desc: "Auditoria visual, contraste e responsividade",
    fromRole: "Dev",
    toRole: "UI/UX",
    placeholderTitle: "Ex: Revisão visual da barra lateral e cards",
    placeholderPrompt: "Audite hierarquia visual, contraste e micro-interações desta tela.",
  },
  {
    id: "design_to_dev",
    label: "Design → Dev",
    desc: "Spec final, tokens e critérios de aceite",
    fromRole: "UI/UX",
    toRole: "Dev",
    placeholderTitle: "Ex: Spec final do modal de Handoff",
    placeholderPrompt: "Implemente o componente seguindo os tokens, espaçamentos e critérios listados acima.",
  },
  {
    id: "bug_report",
    label: "Bug Report",
    desc: "Reprodução, causa raiz e correção guiada",
    fromRole: "UI/UX",
    toRole: "Dev",
    placeholderTitle: "Ex: Overflow no header em 1024px",
    placeholderPrompt: "Investigue a causa raiz do bug descrito acima e proponha correção com teste.",
  },
  {
    id: "prompt_relay",
    label: "Prompt Relay",
    desc: "Prompt estruturado pronto p/ IA do colega",
    fromRole: "IA / Dev",
    toRole: "IA / Time",
    placeholderTitle: "Ex: Prompt estruturado p/ refatorar API",
    placeholderPrompt: "Execute o objetivo descrito respeitando os arquivos e restrições acima.",
  },
];

function splitLines(s: string): string[] {
  return s
    .split("\n")
    .map((l) => l.trim().replace(/^[-•*]\s*/, ""))
    .filter(Boolean);
}

export function HandoffModal({
  open,
  defaultRecipient,
  onClose,
  onSend,
}: {
  open: boolean;
  defaultRecipient: string;
  onClose: () => void;
  onSend: (payload: {
    to: string;
    template: HandoffTemplate;
    title: string;
    project: string;
    branch: string;
    from_role: string;
    to_role: string;
    summary: string;
    files_or_screens: string[];
    decisions: string[];
    open_questions: string[];
    next_steps: string[];
    ready_prompt: string;
  }) => Promise<void>;
}) {
  const [template, setTemplate] = useState<HandoffTemplate>("session_handoff");
  const [to, setTo] = useState(defaultRecipient);
  const [title, setTitle] = useState("");
  const [project, setProject] = useState("AIZap");
  const [branch, setBranch] = useState("main");
  const [fromRole, setFromRole] = useState("Dev");
  const [toRole, setToRole] = useState("UI/UX");
  const [summary, setSummary] = useState("");
  const [filesText, setFilesText] = useState("");
  const [questionsText, setQuestionsText] = useState("");
  const [nextStepsText, setNextStepsText] = useState("");
  const [readyPrompt, setReadyPrompt] = useState("");
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);

  useEffect(() => {
    if (open && defaultRecipient) {
      setTo(defaultRecipient);
    }
  }, [open, defaultRecipient]);

  const activeMeta = TEMPLATES.find((t) => t.id === template) ?? TEMPLATES[0];

  const selectTemplate = (id: HandoffTemplate) => {
    setTemplate(id);
    const meta = TEMPLATES.find((t) => t.id === id);
    if (meta) {
      setFromRole(meta.fromRole);
      setToRole(meta.toRole);
    }
  };

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!title.trim() || !summary.trim()) return;
    setErr(null);
    setBusy(true);
    try {
      await onSend({
        to: (to.trim() || defaultRecipient).trim(),
        template,
        title: title.trim(),
        project: project.trim(),
        branch: branch.trim(),
        from_role: fromRole.trim(),
        to_role: toRole.trim(),
        summary: summary.trim(),
        files_or_screens: splitLines(filesText),
        decisions: [],
        open_questions: splitLines(questionsText),
        next_steps: splitLines(nextStepsText),
        ready_prompt: readyPrompt.trim(),
      });
      setTitle("");
      setSummary("");
      setFilesText("");
      setQuestionsText("");
      setNextStepsText("");
      setReadyPrompt("");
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
      title="Templates & Handoff de Sessão"
      subtitle="Envie contexto estruturado Dev ↔ UI/UX com prompt pronto em 1 clique"
      icon={<Zap className="h-4 w-4" />}
      maxWidth="44rem"
    >
      <form onSubmit={(e) => void submit(e)} className="aizap-scroll flex-1 space-y-4 overflow-y-auto p-5 text-xs">
        <div className="grid grid-cols-2 gap-2 sm:grid-cols-5">
          {TEMPLATES.map((t) => {
            const active = template === t.id;
            return (
              <button
                key={t.id}
                type="button"
                onClick={() => selectTemplate(t.id)}
                className="rounded-xl border px-2.5 py-2 text-left transition"
                style={
                  active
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
                <div className="font-semibold">{t.label}</div>
                <div className="mt-0.5 line-clamp-1 text-[10px] opacity-75">{t.fromRole} → {t.toRole}</div>
              </button>
            );
          })}
        </div>

        <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
          <div>
            <label htmlFor="hf-to" className="mb-1.5 block font-medium text-[var(--aizap-ink-2)]">
              Para (Nome, @handle, +AI ou Sala)
            </label>
            <input
              id="hf-to"
              value={to}
              onChange={(e) => setTo(e.target.value)}
              placeholder={defaultRecipient || "ex: Patrícia Kruschke"}
              className="aizap-well w-full rounded-xl px-3 py-2 text-[var(--aizap-ink-1)] placeholder-[var(--aizap-ink-4)]"
            />
          </div>
          <div>
            <label htmlFor="hf-title" className="mb-1.5 block font-medium text-[var(--aizap-ink-2)]">
              Título do Handoff
            </label>
            <input
              id="hf-title"
              autoFocus
              required
              value={title}
              onChange={(e) => setTitle(e.target.value)}
              placeholder={activeMeta.placeholderTitle}
              className="aizap-well w-full rounded-xl px-3 py-2 text-[var(--aizap-ink-1)] placeholder-[var(--aizap-ink-4)]"
            />
          </div>
        </div>

        <div className="grid grid-cols-2 gap-3 sm:grid-cols-4">
          <div>
            <label htmlFor="hf-proj" className="mb-1 block text-[var(--aizap-ink-2)]">Projeto</label>
            <input
              id="hf-proj"
              value={project}
              onChange={(e) => setProject(e.target.value)}
              className="aizap-well font-mono-tabular w-full rounded-xl px-2.5 py-2 text-[var(--aizap-ink-1)]"
            />
          </div>
          <div>
            <label htmlFor="hf-branch" className="mb-1 block text-[var(--aizap-ink-2)]">Branch</label>
            <input
              id="hf-branch"
              value={branch}
              onChange={(e) => setBranch(e.target.value)}
              className="aizap-well font-mono-tabular w-full rounded-xl px-2.5 py-2 text-[var(--aizap-ink-1)]"
            />
          </div>
          <div>
            <label htmlFor="hf-from" className="mb-1 block text-[var(--aizap-ink-2)]">De (Papel)</label>
            <input
              id="hf-from"
              value={fromRole}
              onChange={(e) => setFromRole(e.target.value)}
              className="aizap-well w-full rounded-xl px-2.5 py-2 text-[var(--aizap-ink-1)]"
            />
          </div>
          <div>
            <label htmlFor="hf-torole" className="mb-1 block text-[var(--aizap-ink-2)]">Para (Papel)</label>
            <input
              id="hf-torole"
              value={toRole}
              onChange={(e) => setToRole(e.target.value)}
              className="aizap-well w-full rounded-xl px-2.5 py-2 text-[var(--aizap-ink-1)]"
            />
          </div>
        </div>

        <div>
          <label htmlFor="hf-summary" className="mb-1.5 block font-medium text-[var(--aizap-ink-2)]">
            Resumo do que foi feito / contexto
          </label>
          <textarea
            id="hf-summary"
            required
            rows={2}
            value={summary}
            onChange={(e) => setSummary(e.target.value)}
            placeholder="O que avançou nesta sessão e qual o objetivo da passagem de bastão..."
            className="aizap-well aizap-autogrow w-full rounded-xl p-3 text-[var(--aizap-ink-1)] placeholder-[var(--aizap-ink-4)]"
          />
        </div>

        <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
          <div>
            <label htmlFor="hf-files" className="mb-1 block text-[var(--aizap-ink-2)]">Arquivos / Telas</label>
            <textarea
              id="hf-files"
              rows={3}
              value={filesText}
              onChange={(e) => setFilesText(e.target.value)}
              placeholder={"apps/web/src/App.tsx\nTela de Checkout"}
              className="aizap-well font-mono-tabular w-full rounded-xl p-2.5 text-[11px] text-[var(--aizap-ink-1)] placeholder-[var(--aizap-ink-4)]"
            />
          </div>
          <div>
            <label htmlFor="hf-qs" className="mb-1 block text-[var(--aizap-ink-2)]">Dúvidas Abertas</label>
            <textarea
              id="hf-qs"
              rows={3}
              value={questionsText}
              onChange={(e) => setQuestionsText(e.target.value)}
              placeholder={"Cor do estado de erro?\nLayout em 390px?"}
              className="aizap-well w-full rounded-xl p-2.5 text-[11px] text-[var(--aizap-ink-1)] placeholder-[var(--aizap-ink-4)]"
            />
          </div>
          <div>
            <label htmlFor="hf-next" className="mb-1 block text-[var(--aizap-ink-2)]">Próximos Passos</label>
            <textarea
              id="hf-next"
              rows={3}
              value={nextStepsText}
              onChange={(e) => setNextStepsText(e.target.value)}
              placeholder={"Revisar no Figma\nAjustar tokens"}
              className="aizap-well w-full rounded-xl p-2.5 text-[11px] text-[var(--aizap-ink-1)] placeholder-[var(--aizap-ink-4)]"
            />
          </div>
        </div>

        <div>
          <label
            htmlFor="hf-prompt"
            className="mb-1.5 flex items-center gap-1.5 font-semibold"
            style={{ color: "var(--aizap-live)" }}
          >
            <Sparkles className="h-3.5 w-3.5" />
            Prompt Pronto para a IA do Destinatário
          </label>
          <textarea
            id="hf-prompt"
            rows={3}
            value={readyPrompt}
            onChange={(e) => setReadyPrompt(e.target.value)}
            placeholder={activeMeta.placeholderPrompt}
            className="aizap-well aizap-autogrow font-mono-tabular w-full rounded-xl p-3 text-[11.5px] text-[var(--aizap-ink-1)] placeholder-[var(--aizap-ink-4)]"
            style={{ borderColor: "color-mix(in oklab, var(--aizap-live) 34%, var(--aizap-border))" }}
          />
        </div>

        {err && (
          <div
            className="rounded-xl px-3.5 py-2.5 font-medium"
            style={{
              backgroundColor: "color-mix(in oklab, var(--aizap-halt) 14%, transparent)",
              color: "var(--aizap-halt)",
            }}
          >
            {err}
          </div>
        )}

        <div
          className="flex items-center justify-between border-t pt-3.5"
          style={{ borderColor: "var(--aizap-border)" }}
        >
          <span className="font-mono-tabular flex items-center gap-1.5 text-[11px] text-[var(--aizap-ink-3)]">
            {fromRole} <ArrowRight className="h-3 w-3" /> {toRole}
          </span>
          <div className="flex gap-2">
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
              style={{
                backgroundColor: "var(--aizap-live)",
                color: "var(--aizap-live-ink)",
              }}
            >
              <Zap className="h-3.5 w-3.5" /> {busy ? "Enviando..." : "Enviar Handoff"}
            </button>
          </div>
        </div>
      </form>
    </NativeDialog>
  );
}
