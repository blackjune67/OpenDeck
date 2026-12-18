import React from "react";
import { Link } from "@tanstack/react-router";
import { useDeck, useSyncedScreen } from "../../shared/deck/queries.js";
import ScreenPreview from "../../shared/deck/ScreenPreview.jsx";
import { actionName, rotationName, slotName } from "../../shared/deck/slotLabels.js";
import { useLive } from "../../shared/live/live.jsx";
import { useT } from "../../shared/i18n/i18n.jsx";
import { Icon } from "../../shared/ui/Icon.jsx";
import { PageHead } from "../../shared/ui/PageHead.jsx";
import { Skeleton } from "../../shared/ui/Skeleton.jsx";
import { openMachineSettings } from "./machineLinks.js";

// Each configured machine's connection: connected, not checked yet, or off with the reason.
function Machines({ machines }) {
  const t = useT();
  if (!machines?.length) return null;
  return (
    <section className="card machines-card" aria-labelledby="machines-title">
      <div className="card-head">
        <h2 id="machines-title" className="card-title">{t("machine.title")}</h2>
        <Link to="/settings" className="btn btn-quiet" onClick={openMachineSettings}>{t("machine.openSettings")}<Icon name="arrowRight" /></Link>
      </div>
      <ul className="machine-list">
        {machines.map((m, i) => (
          <li key={`${i}:${m.name}`} className={`machine-item is-${m.state}`}>
            <span className={`lamp${m.state === "online" ? " is-on" : ""}`} aria-hidden="true" />
            <b>{m.name}</b>
            <span className="machine-state">
              {m.state === "offline" ? t(`machine.reason.${m.reason || "failed"}`) : t(`machine.state.${m.state}`)}
            </span>
          </li>
        ))}
      </ul>
    </section>
  );
}

// D200X 의 물리 버튼 2개와 노브 3개를 실제 기기처럼 한 줄로(버튼 1, 2, 노브 1, 2, 3) 그린다.
// 각 컨트롤 아래에 지금 활성 프로필에서 맡은 기능을 적는다. 좁으면 줄을 바꾼다.
function DeckControls({ deck, physical }) {
  const t = useT();
  const name = (slot) => actionName(physical[slot], deck, t);
  return (
    <div className="preview-controls">
      <ul className="preview-buttons" aria-label={t("profiles.buttons")}>
        {[0, 1].map((i) => {
          const slot = `phys:${i}`;
          const fn = name(slot);
          return (
            <li key={slot} className="preview-control">
              <span className="preview-face" aria-hidden="true"><span className="preview-pbtn" /></span>
              <span className="preview-control-name">{slotName(slot, t)}{fn && ` · ${fn}`}</span>
            </li>
          );
        })}
      </ul>
      <ul className="preview-knobs" aria-label={t("profiles.knobs")}>
        {[0, 1, 2].map((k) => {
          const turn = rotationName(k, physical, deck, t);
          const press = name(`knob:${k}:press`);
          return (
            <li key={k} className="preview-control">
              <span className="preview-face" aria-hidden="true"><span className="preview-dial" /></span>
              <span className="preview-control-name">{t("slot.knob", { n: k + 1 })}{turn && ` · ${turn}`}</span>
              {press && <span className="preview-control-sub">{t("part.press")} · {press}</span>}
            </li>
          );
        })}
      </ul>
    </div>
  );
}

export default function StatusPage() {
  const { live, connected } = useLive();
  const t = useT();
  const { data: deck, isError } = useDeck();
  // 기기 위치(live.view)와 같은 화면만 보여 준다. 어긋나 있는 동안은 동기화 중으로 표시한다.
  const { screen, syncing, failed: syncFailed, retry } = useSyncedScreen(live);
  const head = <PageHead title={t("status.title")} />;
  if (isError && !deck) return <>{head}<p className="notice"><Icon name="alert" />{t("serverUnreachable")}</p></>;
  if (!deck) return <>{head}<Skeleton /></>;
  const dash = <span className="muted">—</span>;
  const on = connected && !!live?.connected;
  const activeProfile = live && deck ? deck.profiles.items.find((p) => p.id === live.active_profile) : null;
  const activeName = live && deck ? activeProfile?.name ?? live.active_profile : null;
  // 물리 버튼·노브는 연결된 기기가 D200X(extra_inputs)일 때만 그린다. D200 이나 모델을 모를 때는 절대 그리지 않는다.
  const controls = on && deck?.model?.extra_inputs === true && activeProfile ? { deck, physical: activeProfile.physical || {} } : null;
  const pageName = live && !syncing ? screen?.page_name : null;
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
          {!connected && live && <span className="hero-foot" role="alert">{t("status.serverError")}</span>}
        </div>
        <div className="card stat">
          <span className="stat-icon"><Icon name="layers" /></span>
          <span className="stat-label">{t("status.activeProfile")}</span>
          <span className="stat-value">{activeName ?? dash}</span>
          {deck && <span className="stat-note">{t("status.profilesCount", { n: deck.profiles.items.length, max: deck.profiles.max_active })}</span>}
        </div>
      </section>

      <section className="card preview" aria-labelledby="preview-title">
        <div className="card-head">
          <div>
            <h2 id="preview-title" className="card-title">
              {t("status.livePreview")}
              {pageName && <span className="chip">{t("deck.pageChip", { name: pageName })}</span>}
            </h2>
          </div>
          <Link to="/profiles" className="btn btn-quiet">{t("status.editKeys")}<Icon name="arrowRight" /></Link>
        </div>
        <div className="preview-body">
          {syncing
            ? <p className="preview-empty" role="status">
                {t(syncFailed ? "status.syncFailed" : "status.syncing")}
                {syncFailed && <> <button type="button" className="btn btn-sm" onClick={retry}><Icon name="rotateCw" />{t("profiles.syncRetry")}</button></>}
              </p>
            : <ScreenPreview screen={screen} />}
          {controls && <DeckControls {...controls} />}
        </div>
      </section>

      <Machines machines={live?.machines} />

      <section className="shortcuts" aria-label={t("status.quick")}>
        <Link to="/profiles" className="card shortcut">
          <span className="shortcut-icon"><Icon name="keyboard" /></span>
          <span className="shortcut-text"><b>{t("nav.profiles")}</b></span>
          <Icon name="arrowRight" className="shortcut-arrow" />
        </Link>
        <Link to="/settings" className="card shortcut">
          <span className="shortcut-icon"><Icon name="sliders" /></span>
          <span className="shortcut-text"><b>{t("nav.settings")}</b></span>
          <Icon name="arrowRight" className="shortcut-arrow" />
        </Link>
      </section>
      </div>
    </>
  );
}
