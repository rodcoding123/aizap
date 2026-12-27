import { useState } from "react";
import type { HandoffTemplate } from "@aizap/protocol";
import { ArrowRight, Sparkles, X, Zap } from "lucide-react";

const TEMPLATES: Array<{
  id: HandoffTemplate;
  label: string;
  fromRole: string;
  toRole: string;
  placeholderTitle: string;
  placeholderPrompt: string;
}> = [
  {
    id: "session_handoff",
    label: "Handoff de Sessão",
    fromRole: "Dev",
    toRole: "UI/UX",
    placeholderTitle: "Ex: Fluxo de Auth + Tela de Contatos",
    placeholderPrompt: "Revise os componentes alterados e sugira ajustes de UX, estados vazios e mobile.",
  },
  {
    id: "ux_review",
    label: "Revisão UI/UX",
    fromRole: "Dev",
    toRole: "UI/UX",
    placeholderTitle: "Ex: Revisão visual da barra lateral e cards",
    placeholderPrompt: "Audite hierarquia visual, contraste e micro-interações desta tela.",
  },
  {
    id: "design_to_dev",
    label: "Design → Dev",
    fromRole: "UI/UX",
    toRole: "Dev",
    placeholderTitle: "Ex: Spec final do modal de Handoff",
    placeholderPrompt: "Implemente o componente seguindo os tokens, espaçamentos e critérios listados acima.",
  },
  {
    id: "bug_report",
    label: "Bug Report",
    fromRole: "UI/UX",
    toRole: "Dev",
    placeholderTitle: "Ex: Overflow no header em 1024px",
    placeholderPrompt: "Investigue a causa raiz do bug descrito acima e proponha correção com teste.",
  },
  {
    id: "prompt_relay",
    label: "Prompt Relay",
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

  if (!open) return null;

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
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 p-4 backdrop-blur-xs">
      <div className="flex max-h-[90vh] w-full max-w-2xl flex-col rounded-2xl border border-white/12 bg-[#101920]">
        <div className="flex items-center justify-between border-b border-white/8 px-5 py-3.5">
          <div className="flex items-center gap-2">
            <Zap className="h-4 w-4 text-emerald-400" />
            <h2 className="text-sm font-semibold text-[#e8eff4]">
              Templates & Handoff de Sessão (Dev ↔ UI/UX · IA ↔ IA)
            </h2>
          </div>
          <button type="button" onClick={onClose} className="text-[#687f90] hover:text-[#e8eff4]">
            <X className="h-4 w-4" />
          </button>
        </div>

        <form onSubmit={(e) => void submit(e)} className="flex-1 space-y-3.5 overflow-y-auto p-5 text-xs">
          {/* Template selector pills */}
          <div className="flex flex-wrap gap-1.5">
            {TEMPLATES.map((t) => (
              <button
                key={t.id}
                type="button"
                onClick={() => selectTemplate(t.id)}
                className={`rounded-lg border px-2.5 py-1.5 font-medium transition ${
                  template === t.id
                    ? "border-emerald-400/50 bg-emerald-500/15 text-emerald-200"
                    : "border-white/8 bg-[#080d11] text-[#9bb0bf] hover:border-white/15"
                }`}
              >
                {t.label}
              </button>
            ))}
          </div>

          <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
            <div>
              <label className="mb-1 block text-[#9bb0bf]">Para (Nome, @handle, +AI ou Sala)</label>
              <input
                value={to}
                onChange={(e) => setTo(e.target.value)}
                placeholder={defaultRecipient || "ex: Patrícia Kruschke"}
                className="w-full rounded-lg border border-white/10 bg-[#080d11] px-3 py-2 text-[#e8eff4] focus:border-emerald-400/60 focus:outline-none"
              />
            </div>
            <div>
              <label className="mb-1 block text-[#9bb0bf]">Título do Handoff</label>
              <input
                required
                value={title}
                onChange={(e) => setTitle(e.target.value)}
                placeholder={activeMeta.placeholderTitle}
                className="w-full rounded-lg border border-white/10 bg-[#080d11] px-3 py-2 text-[#e8eff4] focus:border-emerald-400/60 focus:outline-none"
              />
            </div>
          </div>

          <div className="grid grid-cols-2 gap-3 sm:grid-cols-4">
            <div>
              <label className="mb-1 block text-[#9bb0bf]">Projeto</label>
              <input
                value={project}
                onChange={(e) => setProject(e.target.value)}
                className="font-mono-tabular w-full rounded-lg border border-white/10 bg-[#080d11] px-2.5 py-1.5 text-[#e8eff4] focus:outline-none"
              />
            </div>
            <div>
              <label className="mb-1 block text-[#9bb0bf]">Branch</label>
              <input
                value={branch}
                onChange={(e) => setBranch(e.target.value)}
                className="font-mono-tabular w-full rounded-lg border border-white/10 bg-[#080d11] px-2.5 py-1.5 text-[#e8eff4] focus:outline-none"
              />
            </div>
            <div>
              <label className="mb-1 block text-[#9bb0bf]">De (Papel)</label>
              <input
                value={fromRole}
                onChange={(e) => setFromRole(e.target.value)}
                className="w-full rounded-lg border border-white/10 bg-[#080d11] px-2.5 py-1.5 text-[#e8eff4] focus:outline-none"
              />
            </div>
            <div>
              <label className="mb-1 block text-[#9bb0bf]">Para (Papel)</label>
              <input
                value={toRole}
                onChange={(e) => setToRole(e.target.value)}
                className="w-full rounded-lg border border-white/10 bg-[#080d11] px-2.5 py-1.5 text-[#e8eff4] focus:outline-none"
              />
            </div>
          </div>

          <div>
            <label className="mb-1 block text-[#9bb0bf]">Resumo do que foi feito / contexto</label>
            <textarea
              required
              rows={2}
              value={summary}
              onChange={(e) => setSummary(e.target.value)}
              placeholder="O que avançou nesta sessão e qual o objetivo da passagem de bastão..."
              className="w-full rounded-lg border border-white/10 bg-[#080d11] p-2.5 text-[#e8eff4] focus:border-emerald-400/60 focus:outline-none"
            />
          </div>

          <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
            <div>
              <label className="mb-1 block text-[#9bb0bf]">Arquivos / Telas (1 por linha)</label>
              <textarea
                rows={3}
                value={filesText}
                onChange={(e) => setFilesText(e.target.value)}
                placeholder={"apps/web/src/App.tsx\nTela de Checkout"}
                className="font-mono-tabular w-full rounded-lg border border-white/10 bg-[#080d11] p-2 text-[11px] text-[#e8eff4] focus:outline-none"
              />
            </div>
            <div>
              <label className="mb-1 block text-[#9bb0bf]">Dúvidas Abertas</label>
              <textarea
                rows={3}
                value={questionsText}
                onChange={(e) => setQuestionsText(e.target.value)}
                placeholder={"Cor do estado de erro?\nLayout em 390px?"}
                className="w-full rounded-lg border border-white/10 bg-[#080d11] p-2 text-[11px] text-[#e8eff4] focus:outline-none"
              />
            </div>
            <div>
              <label className="mb-1 block text-[#9bb0bf]">Próximos Passos</label>
              <textarea
                rows={3}
                value={nextStepsText}
                onChange={(e) => setNextStepsText(e.target.value)}
                placeholder={"Revisar no Figma\nAjustar tokens"}
                className="w-full rounded-lg border border-white/10 bg-[#080d11] p-2 text-[11px] text-[#e8eff4] focus:outline-none"
              />
            </div>
          </div>

          <div>
            <label className="mb-1 flex items-center gap-1.5 text-emerald-300">
              <Sparkles className="h-3.5 w-3.5" />
              Prompt Pronto para a IA do Destinatário (1 clique para copiar ou executar)
            </label>
            <textarea
              rows={3}
              value={readyPrompt}
              onChange={(e) => setReadyPrompt(e.target.value)}
              placeholder={activeMeta.placeholderPrompt}
              className="font-mono-tabular w-full rounded-lg border border-emerald-400/30 bg-[#080d11] p-2.5 text-[11px] text-emerald-100 focus:border-emerald-400/60 focus:outline-none"
            />
          </div>

          {err && <div className="rounded-lg bg-rose-500/15 px-3 py-2 text-rose-300">{err}</div>}

          <div className="flex items-center justify-between border-t border-white/8 pt-3">
            <span className="font-mono-tabular flex items-center gap-1 text-[11px] text-[#687f90]">
              {fromRole} <ArrowRight className="h-3 w-3" /> {toRole}
            </span>
            <div className="flex gap-2">
              <button
                type="button"
                onClick={onClose}
                className="rounded-lg border border-white/10 px-4 py-2 text-[#9bb0bf]"
              >
                Cancelar
              </button>
              <button
                type="submit"
                disabled={busy}
                className="flex items-center gap-1.5 rounded-lg bg-[#10b981] px-4 py-2 font-semibold text-[#052019] hover:bg-emerald-400 disabled:opacity-50"
              >
                <Zap className="h-3.5 w-3.5" /> {busy ? "Enviando..." : "Enviar Handoff"}
              </button>
            </div>
          </div>
        </form>
      </div>
    </div>
  );
}
