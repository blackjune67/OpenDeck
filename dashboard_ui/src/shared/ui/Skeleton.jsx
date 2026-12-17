import React from "react";
import { useT } from "../i18n/i18n.jsx";

export function Skeleton() {
  const t = useT();
  return (
    <div className="skeleton" aria-busy="true">
      <span className="visually-hidden">{t("loading")}</span>
      <span /><span /><span />
    </div>
  );
}
