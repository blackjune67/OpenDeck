import React from "react";
import { Link, Outlet } from "@tanstack/react-router";
import { DevicePicker } from "../shared/deck/DevicePicker.jsx";
import { useLive } from "../shared/live/live.jsx";
import { LangSwitch, useT } from "../shared/i18n/i18n.jsx";
import { ThemeSwitch } from "../shared/theme/theme.jsx";
import MachineAlerts from "../features/status/MachineAlerts.jsx";

export default function Layout() {
  const { live, connected } = useLive();
  const t = useT();
  const nav = [
    { to: "/", label: t("nav.status"), exact: true },
    { to: "/profiles", label: t("nav.profiles") },
    { to: "/settings", label: t("nav.settings") },
  ];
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
          <DevicePicker live={live} connected={connected} />
          <ThemeSwitch />
          <LangSwitch />
        </div>
        </div>
      </header>
      <main className="content">
        <div className="content-inner">
          <MachineAlerts />
          <Outlet />
        </div>
      </main>
    </div>
  );
}
