import React from "react";
import ReactDOM from "react-dom/client";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import {
  RouterProvider,
  createHashHistory,
  createRootRoute,
  createRoute,
  createRouter,
  useBlocker,
} from "@tanstack/react-router";
import Layout from "./Layout.jsx";
import { PermissionIntro, takeFirstLaunch } from "../features/settings/PermissionIntro.jsx";
import StatusPage from "../features/status/StatusPage.jsx";
import SettingsPage from "../features/settings/SettingsPage.jsx";
import ProfilesPage from "../features/profiles/ProfilesPage.jsx";
import { LiveProvider } from "../shared/live/live.jsx";
import { Icon } from "../shared/ui/Icon.jsx";
import { ToastProvider } from "../shared/ui/Toast.jsx";
import { LangProvider, useT } from "../shared/i18n/i18n.jsx";
import "../styles/styles.css";

const firstLaunch = takeFirstLaunch(window);
const queryClient = new QueryClient();

// 화면 코드에서 예외가 나도 빈 "Something went wrong!" 대신 다시 시도할 수 있게 한다
function RouteError({ error, reset }) {
  const t = useT();
  return (
    <div className="notice route-error">
      <Icon name="alert" />
      <span>{t("serverUnreachable")} <span className="mono muted">{String(error?.message || error)}</span></span>
      <button type="button" className="btn btn-sm" onClick={() => { reset?.(); queryClient.invalidateQueries(); }}>{t("retry")}</button>
    </div>
  );
}

// Leaving the profile screen with unsaved changes asks there first (save / discard / keep).
// Reload and close keep the browser's own warning (useProfileDraft).
function ProfilesRoute() {
  const [dirty, setDirty] = React.useState(false);
  const leave = useBlocker({ shouldBlockFn: () => dirty, withResolver: true, enableBeforeUnload: false });
  return <ProfilesPage leave={leave} onDirty={setDirty} />;
}

const rootRoute = createRootRoute({ component: Layout, errorComponent: RouteError });
const indexRoute = createRoute({ getParentRoute: () => rootRoute, path: "/", component: StatusPage });
const settingsRoute = createRoute({ getParentRoute: () => rootRoute, path: "/settings", component: SettingsPage });
const profilesRoute = createRoute({ getParentRoute: () => rootRoute, path: "/profiles", component: ProfilesRoute });
const router = createRouter({
  routeTree: rootRoute.addChildren([indexRoute, profilesRoute, settingsRoute]),
  history: createHashHistory(),
});

ReactDOM.createRoot(document.getElementById("root")).render(
  <QueryClientProvider client={queryClient}>
    <LangProvider>
      <ToastProvider>
        <LiveProvider>
          <RouterProvider router={router} />
          {firstLaunch && <PermissionIntro />}
        </LiveProvider>
      </ToastProvider>
    </LangProvider>
  </QueryClientProvider>,
);
