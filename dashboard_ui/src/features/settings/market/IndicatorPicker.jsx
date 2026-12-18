import React from "react";
import { useT } from "../../../shared/i18n/i18n.jsx";
import { Choice, Selection } from "./Choices.jsx";

export default function IndicatorPicker({ id, ...props }) {
  const t = useT();
  const { indicators } = props.spec;
  return <div id={id}>
    <Selection {...props} label={(key) => indicators.find((item) => item.id === key)?.label || key} />
    {[...new Set(indicators.map((item) => item.group))].map((group) => (
      <section key={group}>
        <h4>{t("market." + group)}</h4>
        <div className="market-checks">
          {indicators.filter((item) => item.group === group).map((item) => (
            <Choice key={item.id} id={item.id} {...props}>{item.label}</Choice>
          ))}
        </div>
      </section>
    ))}
  </div>;
}
