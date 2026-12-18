import React from "react";
import { marketProblem } from "../../../domain/marketSettings.js";
import { useT } from "../../../shared/i18n/i18n.jsx";
import { Selection } from "./Choices.jsx";

export default function Portfolio({ names, id, ...props }) {
  const t = useT();
  const [code, setCode] = React.useState("");
  const [error, setError] = React.useState(null);
  const { items, disabled, spec, onChange } = props;
  const add = () => {
    const next = [...items, code.trim()];
    const problem = marketProblem(spec, next);
    if (problem) return setError(problem);
    onChange(next);
    setCode("");
    setError(null);
  };
  const locked = disabled || items.length >= spec.max;
  return <>
    <Selection {...props} label={(item) => names?.[item] ? item + " · " + names[item] : String(item)} />
    <div className="market-add">
      <input id={id} type="text" inputMode="numeric" className="control mono" value={code}
             disabled={locked} aria-label={t("market.code")} placeholder={t("market.code")}
             onChange={(e) => { setCode(e.target.value); setError(null); }}
             onKeyDown={(e) => {
               if (e.key === "Enter" && !e.nativeEvent?.isComposing) { e.preventDefault(); add(); }
             }} />
      <button type="button" className="btn btn-sm" disabled={locked || !code.trim()} onClick={add}>{t("market.add")}</button>
    </div>
    {error && <span role="alert" className="error-text">{t.error(error)}</span>}
  </>;
}
