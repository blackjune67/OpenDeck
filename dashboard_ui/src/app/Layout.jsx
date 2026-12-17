import React from "react";
import { Link, Outlet } from "@tanstack/react-router";
import { useLive } from "../shared/live/live.jsx";
import { LangSwitch, useT } from "../shared/i18n/i18n.jsx";
import { Icon } from "../shared/ui/Icon.jsx";

export default function Layout() {
  const { live } = useLive();
  const t = useT();
  const nav = [
    { to: "/", label: t("nav.status"), icon: "activity", exact: true },
    { to: "/profiles", label: t("nav.profiles"), icon: "keyboard" },
    { to: "/settings", label: t("nav.settings"), icon: "sliders" },
  ];
  const on = !!live?.connected;
  return (
    <div className="shell">
      <aside className="sidebar">
        <div className="brand">
          <span className="brand-mark" aria-hidden="true"><span /><span /><span /><span /><span /><span /></span>
          <span className="brand-text">
            <span className="brand-name">OpenDeck</span>
            <span className="brand-tag">{t("brand.tagline")}</span>
          </span>
        </div>
        <nav className="nav">
          {nav.map((n) => (
            <Link key={n.to} to={n.to} activeOptions={{ exact: !!n.exact }} activeProps={{ className: "is-active" }}>
              <Icon name={n.icon} />
              {n.label}
            </Link>
          ))}
        </nav>
        <div className="sidebar-foot">
          <div className={`device-card${on ? " is-on" : ""}`}>
            <span className={`lamp${on ? " is-on" : ""}`} aria-hidden="true" />
            <span className="device-text">
              <span className="device-model">{live ? live.model : "—"}</span>
              <span className="device-state">
                {live ? t(on ? "status.connected" : "status.disconnected") : t("device.none")}
              </span>
            </span>
          </div>
          <LangSwitch />
        </div>
      </aside>
      <main className="content">
        <div className="content-inner">
          <Outlet />
        </div>
      </main>
    </div>
  );
}
