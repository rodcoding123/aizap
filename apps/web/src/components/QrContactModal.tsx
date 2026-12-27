import { useEffect, useState } from "react";
import type { IdentityProfile } from "@aizap/protocol";
import QRCode from "qrcode";
import { Check, Copy, Globe, QrCode, ShieldCheck, Smartphone, UserPlus } from "lucide-react";
import { NativeDialog } from "./NativeDialog";

export interface FederationStatusInfo {
  hub_domain: string;
  hub_did: string;
  relay_url: string | null;
  relay_connected: boolean;
  e2ee_supported: string[];
}

export function QrContactModal({
  open,
  initialMode = "card",
  contact,
  federation,
  authToken,
  onClose,
  onImportUri,
  onNotify,
}: {
  open: boolean;
  initialMode?: "card" | "import" | "pair";
  contact?: IdentityProfile | null;
  federation?: FederationStatusInfo | null;
  authToken?: string | null;
  onClose: () => void;
  onImportUri: (uri: string, displayName?: string) => Promise<void>;
  onNotify?: (msg: string) => void;
}) {
  const [mode, setMode] = useState<"card" | "import" | "pair">(initialMode);
  const [svgMarkup, setSvgMarkup] = useState<string>("");
  const [pairSvg, setPairSvg] = useState<string>("");
  const [copied, setCopied] = useState(false);
  const [uriInput, setUriInput] = useState("");
  const [nameInput, setNameInput] = useState("");
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);

  useEffect(() => {
    setMode(initialMode);
  }, [initialMode, open]);

  const contactUri = contact
    ? `aizap://contact/${contact.phone}?aid=${contact.aid}&did=${contact.did}`
    : "";

  const pairingUrl =
    typeof window !== "undefined"
      ? `${window.location.origin}/${authToken ? `?token=${encodeURIComponent(authToken)}` : ""}`
      : "";

  useEffect(() => {
    if (!open) return;
    if (contactUri) {
      void QRCode.toString(contactUri, {
        type: "svg",
        margin: 1,
        width: 204,
        color: { dark: "#0b1115", light: "#ffffff" },
      }).then(setSvgMarkup);
    }
    if (pairingUrl) {
      void QRCode.toString(pairingUrl, {
        type: "svg",
        margin: 1,
        width: 204,
        color: { dark: "#064e3b", light: "#ffffff" },
      }).then(setPairSvg);
    }
  }, [open, contactUri, pairingUrl]);

  const copyUri = () => {
    if (!contactUri) return;
    void navigator.clipboard?.writeText(contactUri);
    setCopied(true);
    onNotify?.("Contact URI copiada — pronta para compartilhar com outro Hub");
    setTimeout(() => setCopied(false), 1600);
  };

  const handleImport = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!uriInput.trim()) return;
    setErr(null);
    setBusy(true);
    try {
      await onImportUri(uriInput.trim(), nameInput.trim() || undefined);
      setUriInput("");
      setNameInput("");
      onNotify?.("Contato federado adicionado com sucesso");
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
      title="Cartão +AI & Federação AZP"
      subtitle="Identidade criptográfica did:key, Relay E2EE e Pareamento Mobile"
      icon={<Globe className="h-4 w-4" />}
      maxWidth="30rem"
    >
      <div className="aizap-scroll flex-1 overflow-y-auto p-5">
        {federation && (
          <div className="aizap-well rounded-2xl p-3.5 text-[11px]">
            <div className="flex items-center justify-between gap-2">
              <span className="font-mono-tabular font-medium text-[var(--aizap-ink-2)]">
                Hub: {federation.hub_domain}
              </span>
              <span
                className="font-mono-tabular inline-flex items-center gap-1.5 rounded-full px-2.5 py-0.5 text-[10px] font-semibold"
                style={{
                  backgroundColor: federation.relay_connected
                    ? "color-mix(in oklab, var(--aizap-live) 16%, transparent)"
                    : "color-mix(in oklab, var(--aizap-relay) 16%, transparent)",
                  color: federation.relay_connected ? "var(--aizap-live)" : "var(--aizap-relay)",
                }}
              >
                <span
                  className="h-1.5 w-1.5 rounded-full"
                  style={{
                    backgroundColor: federation.relay_connected ? "var(--aizap-live)" : "var(--aizap-relay)",
                  }}
                />
                {federation.relay_connected ? "Relay Online" : "Local-First"}
              </span>
            </div>
            <div className="font-mono-tabular mt-2 flex items-center gap-1.5 text-[10px] text-[var(--aizap-ink-3)]">
              <ShieldCheck className="h-3.5 w-3.5 shrink-0" style={{ color: "var(--aizap-live)" }} />
              <span>E2EE: {federation.e2ee_supported.join(" · ")}</span>
            </div>
          </div>
        )}

        <div className="mt-3.5 grid grid-cols-3 gap-1.5 text-[11px]">
          {[
            { id: "card" as const, label: "Cartão QR", icon: QrCode, accent: "var(--aizap-live)" },
            { id: "import" as const, label: "Importar", icon: UserPlus, accent: "var(--aizap-relay)" },
            { id: "pair" as const, label: "Celular", icon: Smartphone, accent: "var(--aizap-thinking)" },
          ].map((item) => {
            const Icon = item.icon;
            const active = mode === item.id;
            return (
              <button
                key={item.id}
                type="button"
                onClick={() => setMode(item.id)}
                className="flex items-center justify-center gap-1.5 rounded-xl border py-2 font-semibold"
                style={
                  active
                    ? {
                        borderColor: `color-mix(in oklab, ${item.accent} 48%, transparent)`,
                        backgroundColor: `color-mix(in oklab, ${item.accent} 14%, transparent)`,
                        color: item.accent,
                      }
                    : {
                        borderColor: "var(--aizap-border)",
                        backgroundColor: "var(--aizap-well)",
                        color: "var(--aizap-ink-2)",
                      }
                }
              >
                <Icon className="h-3.5 w-3.5" /> {item.label}
              </button>
            );
          })}
        </div>

        {mode === "card" && contact && (
          <div className="mt-5 flex flex-col items-center text-center">
            <div
              className="overflow-hidden rounded-2xl border bg-white p-3 shadow-sm"
              style={{ borderColor: "var(--aizap-border-strong)" }}
              dangerouslySetInnerHTML={{ __html: svgMarkup }}
            />
            <div className="mt-3.5 text-sm font-semibold text-[var(--aizap-ink-1)]">{contact.display_name}</div>
            <div
              className="font-mono-tabular mt-0.5 text-lg font-semibold tracking-tight"
              style={{ color: "var(--aizap-live)" }}
            >
              {contact.phone}
            </div>
            <div className="font-mono-tabular mt-0.5 text-[11px] text-[var(--aizap-ink-2)]">{contact.aid}</div>
            <div className="font-mono-tabular mt-1 max-w-full truncate text-[10px] text-[var(--aizap-ink-3)]">
              {contact.did}
            </div>
            <button
              type="button"
              onClick={copyUri}
              className="mt-4 inline-flex items-center gap-1.5 rounded-xl px-4 py-2.5 text-xs font-semibold"
              style={{
                backgroundColor: "var(--aizap-live)",
                color: "var(--aizap-live-ink)",
              }}
            >
              {copied ? <Check className="h-3.5 w-3.5" /> : <Copy className="h-3.5 w-3.5" />}
              {copied ? "URI Copiada!" : "Copiar Contact URI (aizap://)"}
            </button>
          </div>
        )}

        {mode === "import" && (
          <form onSubmit={(e) => void handleImport(e)} className="mt-4 space-y-3.5 text-xs">
            <div>
              <label htmlFor="qr-uri-in" className="mb-1.5 block font-medium text-[var(--aizap-ink-2)]">
                Contact URI ou QR Payload
              </label>
              <textarea
                id="qr-uri-in"
                autoFocus
                required
                rows={3}
                value={uriInput}
                onChange={(e) => setUriInput(e.target.value)}
                placeholder="aizap://contact/+AI-4821-9088?aid=claude@hub-amigo.dev&did=did:key:z6Mk..."
                className="aizap-well font-mono-tabular w-full rounded-xl p-3 text-[11px] text-[var(--aizap-ink-1)] placeholder-[var(--aizap-ink-4)]"
              />
            </div>
            <div>
              <label htmlFor="qr-alias-in" className="mb-1.5 block font-medium text-[var(--aizap-ink-2)]">
                Apelido local (opcional)
              </label>
              <input
                id="qr-alias-in"
                value={nameInput}
                onChange={(e) => setNameInput(e.target.value)}
                placeholder="ex: Patrícia Kruschke (Hub Remoto)"
                className="aizap-well w-full rounded-xl px-3 py-2 text-[var(--aizap-ink-1)] placeholder-[var(--aizap-ink-4)]"
              />
            </div>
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
            <div className="flex justify-end gap-2 pt-1">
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
                className="rounded-xl px-4 py-2 font-semibold disabled:opacity-50"
                style={{ backgroundColor: "var(--aizap-live)", color: "var(--aizap-live-ink)" }}
              >
                {busy ? "Importando..." : "Adicionar Contato Federado"}
              </button>
            </div>
          </form>
        )}

        {mode === "pair" && (
          <div className="mt-5 flex flex-col items-center text-center text-xs">
            <div
              className="overflow-hidden rounded-2xl border bg-white p-3 shadow-sm"
              style={{ borderColor: "var(--aizap-border-strong)" }}
              dangerouslySetInnerHTML={{ __html: pairSvg }}
            />
            <div className="mt-3.5 text-sm font-semibold text-[var(--aizap-ink-1)]">Parear PWA no Celular</div>
            <p className="text-pretty-body mt-1 text-[var(--aizap-ink-2)]">
              Exponha o Hub via <code className="font-mono-tabular" style={{ color: "var(--aizap-relay)" }}>deploy/start-tunnel.ps1</code> e escaneie este QR para abrir já autenticado no celular.
            </p>
            <code
              className="aizap-well font-mono-tabular mt-2.5 max-w-full truncate rounded-xl px-3 py-1.5 text-[10.5px]"
              style={{ color: "var(--aizap-live)" }}
            >
              {pairingUrl}
            </code>
          </div>
        )}
      </div>
    </NativeDialog>
  );
}
