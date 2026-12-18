import React from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { readJson, requestJson } from "../../shared/api/client.js";

const url = "api/control-permission";
const queryKey = ["control-permission"];
const send = action => requestJson(url, { method: "PUT", body: { action } });

export function useControlPermission() {
  const client = useQueryClient();
  const [busy, setBusy] = React.useState(false);
  const [failed, setFailed] = React.useState(false);
  const [watchUntil, setWatchUntil] = React.useState(0);
  const { data, isError, refetch } = useQuery({
    queryKey, queryFn: () => readJson(url), retry: false, staleTime: 0,
    refetchOnWindowFocus: "always",
    // The macOS prompt can return before the user decides. Never poll an idle dashboard.
    refetchInterval: ({ state }) => !state.data?.granted && Date.now() < watchUntil ? 2000 : false,
  });
  React.useEffect(() => {
    const refresh = () => refetch();
    const target = globalThis.window;
    target?.addEventListener("focus", refresh);
    return () => target?.removeEventListener("focus", refresh);
  }, [refetch]);

  async function act(action) {
    setFailed(false);
    setBusy(true);
    try {
      let result = await send(action);
      setWatchUntil(Date.now() + 60000);
      if (action === "request" && result.granted === false) {
        result = await send("settings");
      }
      await client.cancelQueries({ queryKey });
      client.setQueryData(queryKey, result);
    } catch {
      setFailed(true);
    } finally {
      setBusy(false);
    }
  }

  const status = isError ? "error" : !data ? "checking" : data.granted ? "granted" : "missing";
  return { data, status, busy, failed, acted: watchUntil > 0, refetch, act };
}
