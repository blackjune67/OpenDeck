import React from "react";
import { Icon } from "./Icon.jsx";
import { useListPlacement } from "./useListPlacement.js";

const same = (a, b) => String(a) === String(b);

// One value from a list, with the list opening right under the field like the app picker.
// The caller owns the choices, their words and what a value means; this only shows them.
//   options   [{ value, label, group?, disabled? }]; options of one group sit together
//   value     the current value (compared as text); onChange(value) runs once, only when the
//             user commits a different one
//   id, label, labelledBy, describedBy, invalid, disabled, className   for the field
// It follows the select-only combobox pattern: Enter, Space or the arrows open it; arrows,
// Home, End and typing move; Enter or a click commits; Escape and a click elsewhere close it
// unchanged; Tab moves on unchanged.
export function Select({ id, value, options, onChange, onInteraction, label, labelledBy, describedBy, invalid, disabled, className = "" }) {
  const field = React.useRef(null);
  const panel = React.useRef(null);
  const listId = React.useId();
  const [open, setOpen] = React.useState(false);
  const [active, setActive] = React.useState(-1);
  React.useEffect(() => {
    if (!open || !onInteraction) return;
    onInteraction(true);
    return () => onInteraction(false);
  }, [open]);
  const typed = React.useRef({ text: "", at: 0 });
  const current = options.findIndex((o) => same(o.value, value));
  const enabled = (i) => i >= 0 && i < options.length && !options[i].disabled;

  const close = () => { setOpen(false); setActive(-1); };
  const show = (at = current) => {
    if (disabled) return;
    setActive(enabled(at) ? at : step(-1, 1));
    setOpen(true);
  };
  const commit = (i) => {
    close();
    field.current?.focus?.();
    if (enabled(i) && !same(options[i].value, value)) onChange(options[i].value);
  };
  // The next choice that can be picked from `from` in direction `dir`.
  function step(from, dir) {
    for (let i = from + dir; i >= 0 && i < options.length; i += dir) if (enabled(i)) return i;
    return from;
  }

  // A different field, other choices or a disabled field: close without choosing.
  const shape = options.map((o) => `${o.value}\u0001${o.disabled ? 1 : 0}`).join("\u0002");
  React.useEffect(() => { close(); }, [shape, disabled, id, label]);
  useListPlacement(open, field, panel, { width: "anchor", minHeight: 44 }, close);
  // A click anywhere else closes it.
  React.useEffect(() => {
    if (!open || typeof document === "undefined") return;
    const away = (e) => {
      if (!field.current?.contains(e.target) && !panel.current?.contains(e.target)) close();
    };
    document.addEventListener("pointerdown", away, true);
    return () => document.removeEventListener("pointerdown", away, true);
  }, [open]);
  // Keep the current or highlighted choice in view inside the list.
  React.useEffect(() => {
    if (open && active >= 0 && typeof document !== "undefined") document.getElementById(`${listId}-${active}`)?.scrollIntoView?.({ block: "nearest" });
  }, [open, active]);

  const find = (key) => {
    const now = Date.now();
    const text = (now - typed.current.at < 600 ? typed.current.text : "") + key.toLowerCase();
    typed.current = { text, at: now };
    const start = text.length === 1 ? Math.max(active, current) + 1 : Math.max(active, 0);
    for (let n = 0; n < options.length; n++) {
      const i = (start + n) % options.length;
      if (enabled(i) && String(options[i].label).toLowerCase().startsWith(text)) return i;
    }
    return -1;
  };
  const onKeyDown = (e) => {
    const { key } = e;
    if (!open) {
      if (["Enter", " ", "ArrowDown", "ArrowUp"].includes(key)) {
        e.preventDefault();
        show(key === "ArrowUp" && current < 0 ? step(options.length, -1) : current);
      } else if (key.length === 1 && !e.metaKey && !e.ctrlKey && !e.altKey) {
        const i = find(key);
        if (i >= 0) show(i);
      }
      return;
    }
    if (key === "Escape") {
      // Only the list closes, not a dialog around it.
      e.preventDefault();
      e.stopPropagation();
      close();
    } else if (key === "Tab") close();
    else if (key === "Enter" || key === " ") { e.preventDefault(); commit(active); }
    else if (key === "ArrowDown") { e.preventDefault(); setActive(step(active, 1)); }
    else if (key === "ArrowUp") { e.preventDefault(); setActive(step(active, -1)); }
    else if (key === "Home") { e.preventDefault(); setActive(step(-1, 1)); }
    else if (key === "End") { e.preventDefault(); setActive(step(options.length, -1)); }
    else if (key.length === 1 && !e.metaKey && !e.ctrlKey && !e.altKey) {
      const i = find(key);
      if (i >= 0) setActive(i);
    }
  };

  const groups = [];
  options.forEach((o, i) => {
    const last = groups[groups.length - 1];
    if (last && last.name === (o.group ?? null)) last.items.push(i);
    else groups.push({ name: o.group ?? null, items: [i] });
  });
  const row = (i) => {
    const o = options[i];
    const chosen = i === current;
    return (
      <li key={`${i}:${o.value}`} id={`${listId}-${i}`} role="option" data-value={String(o.value)}
          aria-selected={chosen} aria-disabled={o.disabled || undefined}
          className={`select-option${chosen ? " is-chosen" : ""}${i === active ? " is-active" : ""}`}
          onMouseDown={(e) => e.preventDefault()} onMouseEnter={() => enabled(i) && setActive(i)}
          onClick={() => enabled(i) && commit(i)}>
        <span className="select-option-label">{o.label}</span>
        {chosen && <Icon name="check" />}
      </li>
    );
  };

  return (
    <>
      <button ref={field} id={id} type="button" role="combobox" value={value == null ? "" : String(value)}
              className={`select-field${open ? " is-open" : ""} ${className}`.trim()} disabled={disabled}
              aria-label={label} aria-labelledby={labelledBy} aria-describedby={describedBy}
              aria-invalid={invalid || undefined} aria-haspopup="listbox" aria-expanded={open} aria-controls={listId}
              aria-activedescendant={open && active >= 0 ? `${listId}-${active}` : undefined}
              onClick={() => (open ? close() : show())} onKeyDown={onKeyDown}>
        <span className="select-value">{current >= 0 ? options[current].label : ""}</span>
        <Icon name="chevronDown" />
      </button>
      <div ref={panel} className="select-list" popover="manual" hidden={!open}>
        <ul id={listId} role="listbox" aria-label={label} aria-labelledby={labelledBy}>
          {groups.map((g, n) => g.name == null ? g.items.map(row) : (
            <li key={`g${n}`} role="group" aria-labelledby={`${listId}-g${n}`}>
              <span id={`${listId}-g${n}`} className="select-group" role="presentation">{g.name}</span>
              <ul role="presentation">{g.items.map(row)}</ul>
            </li>
          ))}
        </ul>
      </div>
    </>
  );
}
