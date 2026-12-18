import React from "react";

export default function ConfirmDialog({ title, children, buttons, danger, focusCancel = false }) {
  const ref = React.useRef(null);
  const cancelRef = React.useRef(null);
  React.useEffect(() => { (focusCancel ? cancelRef : ref).current?.focus(); }, [focusCancel]);
  const cancel = buttons[buttons.length - 1];
  const dialogKey = e => {
    if (e.key === "Escape") return cancel.onClick();
    if (!focusCancel || e.key !== "Tab") return;
    const buttons = e.currentTarget.querySelectorAll("button:enabled");
    const first = buttons[0], last = buttons[buttons.length - 1];
    if (e.target === (e.shiftKey ? first : last)) {
      e.preventDefault();
      (e.shiftKey ? last : first).focus();
    }
  };
  return (
    <div className="dialog-overlay" onMouseDown={(e) => e.target === e.currentTarget && cancel.onClick()}>
      <div ref={ref} role="dialog" aria-modal="true" aria-label={title} tabIndex={-1} className="dialog"
           onKeyDown={dialogKey}>
        <h3>{title}</h3>
        {children}
        <div className="dialog-buttons">
          {buttons.map((b, i) => (
            <button key={b.label} ref={b === cancel ? cancelRef : undefined} type="button" disabled={b.disabled} className={`btn${i === 0 ? (danger ? " btn-danger-solid" : " btn-primary") : ""}`} onClick={b.onClick}>{b.label}</button>
          ))}
        </div>
      </div>
    </div>
  );
}
