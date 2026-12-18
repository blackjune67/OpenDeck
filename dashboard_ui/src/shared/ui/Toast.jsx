import React from "react";
import { useT } from "../i18n/i18n.jsx";
import { Icon } from "./Icon.jsx";

// ---- 토스트: 저장·이름 변경 같은 결과를 잠깐 띄웠다가 스스로 사라진다 (브라우저 alert 대신) ----
const ToastContext = React.createContext(() => {});
export const useToast = () => React.useContext(ToastContext);

export function ToastProvider({ children }) {
  const [items, setItems] = React.useState([]);
  const seq = React.useRef(0);
  const dismiss = React.useCallback((id) => setItems((xs) => xs.filter((x) => x.id !== id)), []);
  const push = React.useCallback((text, kind = "success", action) => {
    if (!text) return;
    const id = ++seq.current;
    setItems((xs) => [...xs.slice(-3), { id, text, kind, action }]);
    const timer = window.setTimeout(() => dismiss(id), action ? 8000 : kind === "error" ? 6000 : 3500);
    if (action) return () => {
      window.clearTimeout(timer);
      dismiss(id);
    };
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
          {x.action && <button type="button" className="btn btn-sm toast-action"
            onClick={() => { onDismiss(x.id); x.action.onClick(); }}>{x.action.label}</button>}
          <button type="button" className="toast-close" aria-label={t("toast.close")} onClick={() => onDismiss(x.id)}>
            <Icon name="x" />
          </button>
        </div>
      ))}
    </div>
  );
}
