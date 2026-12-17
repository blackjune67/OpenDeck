import React from "react";
import { useQueryClient } from "@tanstack/react-query";
import { useT } from "./i18n.jsx";

// 서버가 오류(503 등)를 주면 예외로 던진다. 그래야 react-query 가 다시 시도하고,
// 그동안 마지막으로 받은 정상 데이터를 그대로 보여 준다 (오류 본문을 데이터로 쓰지 않는다).
export async function getJson(url) {
  const r = await fetch(url);
  if (!r.ok) throw new Error(`${url}: HTTP ${r.status}`);
  return r.json();
}

// 모델 자동 감지가 실패했을 때 솔직하게 알리고, 설정(device_model)을 한 번에 바꾸게 한다. 추측은 하지 않는다.
export function ModelHint({ model, source }) {
  const t = useT();
  const qc = useQueryClient();
  const [busy, setBusy] = React.useState(false);
  const [error, setError] = React.useState("");
  if (source !== "default" && source !== "manual") return null;
  const setModel = async (value) => {
    setBusy(true);
    setError("");
    try {
      const r = await fetch("api/settings", {
        method: "PUT",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ values: { device_model: value } }),
      });
      if (!r.ok) {
        const body = await r.json().catch(() => ({}));
        setError(t.error(body.errors?.device_model || body.error || String(r.status)));
      }
    } catch (e) {
      setError(t("serverUnreachable"));
    }
    setBusy(false);
    qc.invalidateQueries({ queryKey: ["deck"] });
    qc.invalidateQueries({ queryKey: ["settings"] });
  };
  return (
    <span className="model-hint">
      {source === "default"
        ? <>{t("model.notDetected", { model })}<button type="button" className="btn btn-sm" disabled={busy} onClick={() => setModel("D200X")}>{t("model.isD200X")}</button></>
        : <>{t("model.manual", { model })}<button type="button" className="btn btn-sm btn-quiet" disabled={busy} onClick={() => setModel(null)}>{t("model.useAuto")}</button></>}
      {error && <span className="error-text">{error}</span>}
    </span>
  );
}

// Lucide icon paths (ISC license), drawn at 16px with a 1.5 stroke via the .icon class.
const PATHS = {
  activity: <path d="M22 12h-2.48a2 2 0 0 0-1.93 1.46l-2.35 8.36a.25.25 0 0 1-.48 0L9.24 2.18a.25.25 0 0 0-.48 0l-2.35 8.36A2 2 0 0 1 4.49 12H2" />,
  keyboard: (
    <>
      <path d="M10 8h.01" /><path d="M12 12h.01" /><path d="M14 8h.01" /><path d="M16 12h.01" />
      <path d="M18 8h.01" /><path d="M6 8h.01" /><path d="M7 16h10" /><path d="M8 12h.01" />
      <rect width="20" height="16" x="2" y="4" rx="2" />
    </>
  ),
  sliders: (
    <>
      <line x1="21" x2="14" y1="4" y2="4" /><line x1="10" x2="3" y1="4" y2="4" />
      <line x1="21" x2="12" y1="12" y2="12" /><line x1="8" x2="3" y1="12" y2="12" />
      <line x1="21" x2="16" y1="20" y2="20" /><line x1="12" x2="3" y1="20" y2="20" />
      <line x1="14" x2="14" y1="2" y2="6" /><line x1="8" x2="8" y1="10" y2="14" />
      <line x1="16" x2="16" y1="18" y2="22" />
    </>
  ),
  plus: (<><path d="M5 12h14" /><path d="M12 5v14" /></>),
  rotateCcw: (<><path d="M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8" /><path d="M3 3v5h5" /></>),
  rotateCw: (<><path d="M21 12a9 9 0 1 1-9-9c2.52 0 4.93 1 6.74 2.74L21 8" /><path d="M21 3v5h-5" /></>),
  pencil: (<><path d="M21.174 6.812a1 1 0 0 0-3.986-3.987L3.842 16.174a2 2 0 0 0-.5.83l-1.321 4.352a.5.5 0 0 0 .623.622l4.353-1.32a2 2 0 0 0 .83-.497z" /><path d="m15 5 4 4" /></>),
  copy: (<><rect width="14" height="14" x="8" y="8" rx="2" ry="2" /><path d="M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2" /></>),
  trash: (<><path d="M3 6h18" /><path d="M19 6v14c0 1-1 2-2 2H7c-1 0-2-1-2-2V6" /><path d="M8 6V4c0-1 1-2 2-2h4c1 0 2 1 2 2v2" /></>),
  check: <path d="M20 6 9 17l-5-5" />,
  x: (<><path d="M18 6 6 18" /><path d="m6 6 12 12" /></>),
  zap: <path d="M4 14a1 1 0 0 1-.78-1.63l9.9-10.2a.5.5 0 0 1 .86.46l-1.92 6.02A1 1 0 0 0 13 10h7a1 1 0 0 1 .78 1.63l-9.9 10.2a.5.5 0 0 1-.86-.46l1.92-6.02A1 1 0 0 0 11 14z" />,
  search: (<><circle cx="11" cy="11" r="8" /><path d="m21 21-4.3-4.3" /></>),
  arrowRight: (<><path d="M5 12h14" /><path d="m12 5 7 7-7 7" /></>),
  alert: (<><circle cx="12" cy="12" r="10" /><line x1="12" x2="12" y1="8" y2="12" /><line x1="12" x2="12.01" y1="16" y2="16" /></>),
  checkCircle: (<><circle cx="12" cy="12" r="10" /><path d="m9 12 2 2 4-4" /></>),
  layers: (<><path d="M12.83 2.18a2 2 0 0 0-1.66 0L2.6 6.08a1 1 0 0 0 0 1.83l8.58 3.91a2 2 0 0 0 1.66 0l8.58-3.9a1 1 0 0 0 0-1.83Z" /><path d="m22 17.65-9.17 4.16a2 2 0 0 1-1.66 0L2 17.65" /><path d="m22 12.65-9.17 4.16a2 2 0 0 1-1.66 0L2 12.65" /></>),
  cpu: (<><rect width="16" height="16" x="4" y="4" rx="2" /><rect width="6" height="6" x="9" y="9" rx="1" /><path d="M15 2v2" /><path d="M15 20v2" /><path d="M2 15h2" /><path d="M2 9h2" /><path d="M20 15h2" /><path d="M20 9h2" /><path d="M9 2v2" /><path d="M9 20v2" /></>),
  folder: <path d="M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z" />,
  arrowUp: (<><path d="m5 12 7-7 7 7" /><path d="M12 19V5" /></>),
  chevronRight: <path d="m9 18 6-6-6-6" />,
  chevronLeft: <path d="m15 18-6-6 6-6" />,
  image: (<><rect width="18" height="18" x="3" y="3" rx="2" ry="2" /><circle cx="9" cy="9" r="2" /><path d="m21 15-3.086-3.086a2 2 0 0 0-2.828 0L6 21" /></>),
  lock: (<><rect width="18" height="11" x="3" y="11" rx="2" ry="2" /><path d="M7 11V7a5 5 0 0 1 10 0v4" /></>),
  home: (<><path d="M15 21v-8a1 1 0 0 0-1-1h-4a1 1 0 0 0-1 1v8" /><path d="M3 10a2 2 0 0 1 .709-1.528l7-5.999a2 2 0 0 1 2.582 0l7 5.999A2 2 0 0 1 21 10v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z" /></>),
  sparkles: (<><path d="M9.937 15.5A2 2 0 0 0 8.5 14.063l-6.135-1.582a.5.5 0 0 1 0-.962L8.5 9.936A2 2 0 0 0 9.937 8.5l1.582-6.135a.5.5 0 0 1 .963 0L14.063 8.5A2 2 0 0 0 15.5 9.937l6.135 1.581a.5.5 0 0 1 0 .964L15.5 14.063a2 2 0 0 0-1.437 1.437l-1.582 6.135a.5.5 0 0 1-.963 0z" /><path d="M20 3v4" /><path d="M22 5h-4" /></>),
  move: (<><path d="M12 2v20" /><path d="m15 19-3 3-3-3" /><path d="m19 9 3 3-3 3" /><path d="M2 12h20" /><path d="m5 9-3 3 3 3" /><path d="m9 5 3-3 3 3" /></>),
  hash: (<><line x1="4" x2="20" y1="9" y2="9" /><line x1="4" x2="20" y1="15" y2="15" /><line x1="10" x2="8" y1="3" y2="21" /><line x1="16" x2="14" y1="3" y2="21" /></>),
};

export function Icon({ name, className = "" }) {
  return (
    <svg className={`icon${className ? " " + className : ""}`} viewBox="0 0 24 24" aria-hidden="true" focusable="false">
      {PATHS[name]}
    </svg>
  );
}

export function Skeleton() {
  const t = useT();
  return (
    <div className="skeleton" aria-busy="true">
      <span className="visually-hidden">{t("loading")}</span>
      <span /><span /><span />
    </div>
  );
}

// ---- 토스트: 저장·이름 변경 같은 결과를 잠깐 띄웠다가 스스로 사라진다 (브라우저 alert 대신) ----
const ToastContext = React.createContext(() => {});
export const useToast = () => React.useContext(ToastContext);

export function ToastProvider({ children }) {
  const [items, setItems] = React.useState([]);
  const seq = React.useRef(0);
  const dismiss = React.useCallback((id) => setItems((xs) => xs.filter((x) => x.id !== id)), []);
  const push = React.useCallback((text, kind = "success") => {
    if (!text) return;
    const id = ++seq.current;
    setItems((xs) => [...xs.slice(-3), { id, text, kind }]);
    window.setTimeout(() => dismiss(id), kind === "error" ? 6000 : 3500);
  }, [dismiss]);
  return (
    <ToastContext.Provider value={push}>
      {children}
      <ToastRegion items={items} onDismiss={dismiss} />
    </ToastContext.Provider>
  );
}

function ToastRegion({ items, onDismiss }) {
  const t = useT();
  return (
    <div className="toasts" role="region" aria-live="polite" aria-label="Notifications">
      {items.map((x) => (
        <div key={x.id} className={`toast is-${x.kind}`} role={x.kind === "error" ? "alert" : "status"}>
          <Icon name={x.kind === "error" ? "alert" : "checkCircle"} className="toast-icon" />
          <span className="toast-text">{x.text}</span>
          <button type="button" className="toast-close" aria-label={t("toast.close")} onClick={() => onDismiss(x.id)}>
            <Icon name="x" />
          </button>
        </div>
      ))}
    </div>
  );
}

export function PageHead({ title, subtitle, children }) {
  return (
    <header className="page-head">
      <div className="page-head-text">
        <h1 className="page-title">{title}</h1>
        {subtitle && <p className="page-subtitle">{subtitle}</p>}
      </div>
      {children}
    </header>
  );
}

