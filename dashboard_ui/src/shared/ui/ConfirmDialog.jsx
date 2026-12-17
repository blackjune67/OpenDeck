import React from "react";

export default function ConfirmDialog({ title, children, buttons, danger }) {
  const ref = React.useRef(null);
  React.useEffect(() => { ref.current?.focus(); }, []);
  const cancel = buttons[buttons.length - 1];
  return (
    <div className="dialog-overlay" onMouseDown={(e) => e.target === e.currentTarget && cancel.onClick()}>
      <div ref={ref} role="dialog" aria-modal="true" aria-label={title} tabIndex={-1} className="dialog"
           onKeyDown={(e) => e.key === "Escape" && cancel.onClick()}>
        <h3>{title}</h3>
        {children}
        <div className="dialog-buttons">
          {buttons.map((b, i) => (
            <button key={b.label} type="button" disabled={b.disabled} className={`btn${i === 0 ? (danger ? " btn-danger-solid" : " btn-primary") : ""}`} onClick={b.onClick}>{b.label}</button>
          ))}
        </div>
      </div>
    </div>
  );
}
