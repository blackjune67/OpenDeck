import React from "react";
import { sendJson } from "../../shared/api/client.js";
import { useT } from "../../shared/i18n/i18n.jsx";
import ConfirmDialog from "../../shared/ui/ConfirmDialog.jsx";
import { Icon } from "../../shared/ui/Icon.jsx";
import { hasAddress, nextStep } from "../../domain/machineConnection.js";

// The connection check under one machine row: check with the address being typed (saved or
// not), then the step that fixes what failed: trust a new host, or install OpenDeck's key
// with the Mac's password once. The password lives only in this dialog's state, is cleared
// the moment it is sent or the dialog closes, and never goes through the query cache.
// The host key file on the Mac whose fingerprint was shown (ssh-keyscan's type name).
const hostKeyFile = (type) => {
  const kind = type?.startsWith("ecdsa") ? "ecdsa" : type === "ssh-rsa" ? "rsa" : "ed25519";
  return `/etc/ssh/ssh_host_${kind}_key.pub`;
};

export default function MachineConnection({ ssh, mole, disabled }) {
  const t = useT();
  const address = typeof ssh === "string" ? ssh.trim() : "";
  const [result, setResult] = React.useState(null);
  const [busy, setBusy] = React.useState(false);
  const [dialog, setDialog] = React.useState(null); // "trust" | "install"
  const [password, setPassword] = React.useState("");
  const [copied, setCopied] = React.useState(false);
  // A result belongs to the address it was made for: an answer that arrives after the address
  // changed is dropped, and so is anything it would have started.
  const current = React.useRef(address);
  current.current = address;
  React.useEffect(() => { setResult(null); setDialog(null); setPassword(""); setCopied(false); }, [address]);
  if (!hasAddress(address)) return null;

  const post = async (path, body) => {
    setBusy(true);
    let r;
    try {
      r = await sendJson("POST", `api/machines/${path}`, body, { fallbackBody: {} });
    } catch {
      r = { ok: false, status: 0, body: {} };
    } finally {
      setBusy(false);
    }
    return current.current === body.ssh ? r : null;
  };
  const check = async () => {
    setCopied(false);
    const r = await post("check", { ssh: address, mole: !!mole });
    if (!r) return;
    setResult(r.status === 409 ? { ok: false, reason: "busy" } : r.ok ? r.body : { ok: false, reason: "failed" });
  };
  const trust = async () => {
    setDialog(null);
    const r = await post("trust", { ssh: address, fingerprint: result.fingerprint });
    if (!r) return;
    if (r.ok) return check();
    setResult({ ok: false, reason: r.body?.error === "host_changed" ? "host_changed" : r.body?.error === "fingerprint_mismatch" ? "fingerprint_mismatch" : "trust_failed" });
  };
  const install = async (e) => {
    e?.preventDefault();
    const typed = password;
    setPassword("");
    setDialog(null);
    if (!typed) return;
    const r = await post("install-key", { ssh: address, password: typed });
    if (!r) return;
    setResult(r.status === 409 ? { ok: false, reason: "busy" } : r.ok ? r.body : { ok: false, reason: "failed" });
  };
  const close = () => { setPassword(""); setDialog(null); };
  const step = nextStep(result);
  const copy = async () => {
    try { await navigator.clipboard.writeText(result.public_key); setCopied(true); } catch { setCopied(false); }
  };

  return (
    <div className="machine-check" aria-live="polite">
      <div className="machine-check-bar">
        <button type="button" className="btn btn-sm" disabled={disabled || busy} onClick={check}>
          <Icon name="activity" />{t("machine.check")}
        </button>
        {busy && <span className="machine-badge is-busy" role="status">{t("machine.checking")}</span>}
        {!busy && result?.ok && (
          <span className="machine-badge is-ok"><Icon name="checkCircle" />{t(result.installed ? "machine.installed" : "machine.connected")}</span>
        )}
        {!busy && result && !result.ok && (
          <span className="machine-badge is-bad"><Icon name="alert" />{t(`machine.reason.${result.reason}`)}</span>
        )}
      </div>
      {result?.ok && result.summary && (
        <p className="machine-summary">
          {t("machine.summary", { name: result.summary.name, macos: result.summary.macos, cpu: result.summary.cpu, memory: result.summary.memory_gb })}
        </p>
      )}
      {result?.warning === "mole_missing" && <p className="machine-hint">{t("machine.moleMissing")}</p>}
      {result && !result.ok && (
        <div className="machine-hint">
          <p>{t(`machine.help.${result.reason}`, { left: result.left ?? "", wait: result.retry_after ?? "" })}</p>
          {result.detail && <code className="machine-detail">{result.detail}</code>}
          {step === "trust" && (
            <>
              <p className="machine-fingerprint"><span>{t("machine.fingerprint")}</span> <code>{result.fingerprint}</code></p>
              <button type="button" className="btn btn-sm btn-primary" disabled={disabled || busy} onClick={() => setDialog("trust")}>
                <Icon name="lock" />{t("machine.trust")}
              </button>
            </>
          )}
          {step === "install" && (
            <button type="button" className="btn btn-sm btn-primary" disabled={disabled || busy} onClick={() => setDialog("install")}>
              <Icon name="lock" />{t("machine.install")}
            </button>
          )}
          {step === "copyKey" && (
            <>
              <code className="machine-key">{result.public_key}</code>
              <button type="button" className="btn btn-sm" onClick={copy}><Icon name="copy" />{t(copied ? "machine.copied" : "machine.copyKey")}</button>
            </>
          )}
        </div>
      )}
      {dialog === "trust" && (
        <ConfirmDialog title={t("machine.trustTitle")} buttons={[
          { label: t("machine.trust"), onClick: trust },
          { label: t("dialog.cancel"), onClick: close },
        ]}>
          <p>{t("machine.trustBody", { host: address, file: hostKeyFile(result.key_type) })}</p>
          <p><code className="machine-fingerprint-big">{result.fingerprint}</code></p>
        </ConfirmDialog>
      )}
      {dialog === "install" && (
        <ConfirmDialog title={t("machine.installTitle")} buttons={[
          { label: t("machine.install"), onClick: install, disabled: !password },
          { label: t("dialog.cancel"), onClick: close },
        ]}>
          <form onSubmit={install}>
            <p>{t("machine.installBody", { host: address })}</p>
            <label className="machine-password">
              {t("machine.password")}
              <input className="control" type="password" autoComplete="off" autoCorrect="off" autoCapitalize="off"
                     spellCheck={false} value={password} onChange={(e) => setPassword(e.target.value)} autoFocus />
            </label>
            <p className="machine-hint">{t("machine.passwordNote")}</p>
          </form>
        </ConfirmDialog>
      )}
    </div>
  );
}
