import React from "react";
import { useQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { readJson } from "../../shared/api/client.js";
import { useDeck, useDeckScreen } from "../../shared/deck/queries.js";
import { ModelHint } from "../../shared/deck/ModelHint.jsx";
import { useLive } from "../../shared/live/live.jsx";
import { useT } from "../../shared/i18n/i18n.jsx";
import { Icon } from "../../shared/ui/Icon.jsx";
import { PageHead } from "../../shared/ui/PageHead.jsx";
import { Skeleton } from "../../shared/ui/Skeleton.jsx";

function useStatus() {
  return useQuery({
    queryKey: ["status"],
    queryFn: () => readJson("api/status"),
    refetchInterval: 2000,
  });
}

function ScreenPreview({ screen }) {
  const t = useT();
  const keys = screen?.keys || [];
  if (!keys.some((k) => k.icon)) return <p className="preview-empty">{t("status.noScreen")}</p>;
  return (
    <div className="preview-keys">
      {Array.from({ length: 14 }, (_, i) => {
        const k = keys.find((x) => x.slot === `btn:${i}`);
        return (
          <span key={i} className={`preview-key${i === 13 ? " is-wide" : ""}`}>
            {k?.icon && <img src={`api/deck/screen/icon/${i}.png?rev=${k.rev}`} alt="" draggable={false}
                             onError={(e) => { e.currentTarget.style.visibility = "hidden"; }} />}
          </span>
        );
      })}
    </div>
  );
}

export default function StatusPage() {
  const { data, isError } = useStatus();
  const { live } = useLive();
  const t = useT();
  const { data: deck } = useDeck();
  const { data: screen } = useDeckScreen();
  const head = <PageHead title={t("status.title")} subtitle={t("status.subtitle")} />;
  if (isError && !data) return <>{head}<p className="notice"><Icon name="alert" />{t("serverUnreachable")}</p></>;
  if (!data) return <>{head}<Skeleton /></>;
  const dash = <span className="muted">—</span>;
  const on = !!live?.connected;
  const activeName = live && deck ? deck.profiles.items.find((p) => p.id === live.active_profile)?.name ?? live.active_profile : null;
  return (
    <>
      {head}
      <div className="status-layout">
      <section className="overview" aria-label={t("status.figures")}>
        <div className={`card hero${on ? " is-on" : ""}`}>
          <div className="hero-top">
            <span className="hero-icon"><Icon name="cpu" /></span>
            <span className={`pill${on ? " is-on" : ""}`}>
              <span className={`lamp${on ? " is-on" : ""}`} aria-hidden="true" />
              {live ? t(on ? "status.connected" : "status.disconnected") : t("status.waiting")}
            </span>
          </div>
          <span className="hero-label">{t("status.model")}</span>
          <span className="hero-value">{live ? live.model : "—"}</span>
          {live && <ModelHint model={live.model} source={live.model_source} />}
          <span className="hero-foot">
            {t(data.ok ? "status.serverRunning" : "status.serverError")} · <span className="mono">127.0.0.1</span>
          </span>
        </div>
        <div className="card stat">
          <span className="stat-icon"><Icon name="layers" /></span>
          <span className="stat-label">{t("status.activeProfile")}</span>
          <span className="stat-value">{activeName ?? dash}</span>
          {deck && <span className="stat-note">{t("status.profilesCount", { n: deck.profiles.items.length, max: deck.profiles.max_active })}</span>}
        </div>
        <div className="card stat">
          <span className="stat-icon"><Icon name="hash" /></span>
          <span className="stat-label">{t("status.page")}</span>
          <span className="stat-value">{live ? (screen?.page_name || live.page) : dash}</span>
          {live && screen?.page_name && <span className="stat-note mono">#{live.page}</span>}
        </div>
      </section>

      <section className="card preview" aria-labelledby="preview-title">
        <div className="card-head">
          <div>
            <h2 id="preview-title" className="card-title">{t("status.livePreview")}</h2>
            <p className="card-sub">{t("status.livePreviewNote")}</p>
          </div>
          <Link to="/profiles" className="btn btn-quiet">{t("status.editKeys")}<Icon name="arrowRight" /></Link>
        </div>
        <div className="preview-body"><ScreenPreview screen={screen} /></div>
      </section>

      <section className="shortcuts" aria-label={t("status.quick")}>
        <Link to="/profiles" className="card shortcut">
          <span className="shortcut-icon"><Icon name="keyboard" /></span>
          <span className="shortcut-text"><b>{t("nav.profiles")}</b><span>{t("status.quickProfiles")}</span></span>
          <Icon name="arrowRight" className="shortcut-arrow" />
        </Link>
        <Link to="/settings" className="card shortcut">
          <span className="shortcut-icon"><Icon name="sliders" /></span>
          <span className="shortcut-text"><b>{t("nav.settings")}</b><span>{t("status.quickSettings")}</span></span>
          <Icon name="arrowRight" className="shortcut-arrow" />
        </Link>
      </section>
      </div>
    </>
  );
}
