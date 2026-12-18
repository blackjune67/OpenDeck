import React from "react";
import { useQuery } from "@tanstack/react-query";
import { sectorChoices, toggle } from "../../../domain/marketSettings.js";
import { readJson } from "../../../shared/api/client.js";
import { useT } from "../../../shared/i18n/i18n.jsx";
import { Choice, Selection } from "./Choices.jsx";

export default function SectorPicker({ saved, enabled, id, ...props }) {
  const t = useT();
  const [query, setQuery] = React.useState("");
  const { items, spec, onChange, disabled } = props;
  const { data, isError, isFetching, refetch } = useQuery({
    queryKey: ["market", "sectors"], queryFn: () => readJson("api/market/sectors"),
    enabled: enabled && !disabled, staleTime: 60000, retry: false, refetchOnWindowFocus: false,
  });
  const source = enabled ? data : null;
  const state = !enabled ? "disabled" : isError ? (source?.names?.length ? "stale" : "unavailable") : source?.state;
  const names = sectorChoices(source, spec.default, saved, items, query);
  const missing = (name) => state === "fresh" && source.complete && !source.names.includes(name);
  return <>
    <Selection {...props} />
    <input id={id} type="search" className="control" value={query} disabled={disabled}
           aria-label={t("market.search")} placeholder={t("market.search")} onChange={(e) => setQuery(e.target.value)}
           onKeyDown={(e) => {
             if (e.key !== "Enter" || e.nativeEvent?.isComposing || e.isComposing || e.keyCode === 229) return;
             e.preventDefault();
             if (names.length === 1 && !items.includes(names[0])) onChange(toggle(items, names[0], spec));
           }} />
    {!disabled && <div className="market-feedback" role="status">
      {isFetching ? t("market.loading") : state !== "fresh" && state && t("market." + state)}
      {state === "stale" && source.updated_at && " · " + new Date(source.updated_at).toLocaleString()}
      {enabled && state !== "fresh" && !isFetching &&
        <button type="button" className="btn btn-sm" onClick={() => refetch()}>{t("retry")}</button>}
    </div>}
    <div className="market-checks">
      {names.map((name) => <Choice key={name} id={name} {...props}>
        {name}{missing(name) && <small> · {t("market.missing")}</small>}
      </Choice>)}
      {!names.length && <span className="muted">{t("market.noResults")}</span>}
    </div>
  </>;
}
