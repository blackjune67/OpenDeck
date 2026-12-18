import React from "react";
import { Link, Outlet } from "@tanstack/react-router";
import { useLive } from "../shared/live/live.jsx";
import { LangSwitch, useT } from "../shared/i18n/i18n.jsx";
import { ThemeSwitch } from "../shared/theme/theme.jsx";

export default function Layout() {
  const { live } = useLive();
  const t = useT();
  const nav = [
    { to: "/", label: t("nav.status"), exact: true },
    { to: "/profiles", label: t("nav.profiles") },
    { to: "/settings", label: t("nav.settings") },
  ];
  const on = !!live?.connected;
  return (
    <div className="shell">
      <header className="topbar">
        {/* The bar spans the window; its contents line up with the page body (.content-inner). */}
        <div className="topbar-inner">
        <div className="brand">
          <span className="brand-mark" aria-hidden="true"><span /><span /><span /><span /><span /><span /></span>
          <span className="brand-name">OpenDeck</span>
        </div>
        <nav className="nav">
          {nav.map((n) => (
            <Link key={n.to} to={n.to} activeOptions={{ exact: !!n.exact }} activeProps={{ className: "is-active" }}>
              {n.label}
            </Link>
          ))}
        </nav>
        <div className="topbar-right">
          <span className={`device-pill${on ? " is-on" : ""}`}>
            <span className={`lamp${on ? " is-on" : ""}`} aria-hidden="true" />
            {live ? (
              <>
                <span className="device-model">{live.model}</span>
                <span className="device-state">{t(on ? "status.connected" : "status.disconnected")}</span>
              </>
            ) : (
              <span className="device-state">{t("device.none")}</span>
            )}
          </span>
          <ThemeSwitch />
          <LangSwitch />
        </div>
        </div>
      </header>
      <main className="content">
        <div className="content-inner">
          <Outlet />
        </div>
      </main>
    </div>
  );
}
