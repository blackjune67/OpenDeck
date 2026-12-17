import React from "react";
import { useQueryClient } from "@tanstack/react-query";
import { DECK_KEY, SCREEN_KEY } from "../deck/queries.js";

const LiveContext = React.createContext({ live: null, connected: false });
export const useLive = () => React.useContext(LiveContext);

// 장치 쪽 상태 변화(프로필 전환·페이지·연결)를 새로고침 없이 받는다. 편집 중인 초안은 건드리지 않고
// 서버 데이터 쿼리만 다시 읽게 한다.
export function LiveProvider({ children }) {
  const qc = useQueryClient();
  const [state, setState] = React.useState({ live: null, connected: false });
  React.useEffect(() => {
    const es = new EventSource("api/events");
    es.addEventListener("state", (e) => {
      setState({ live: JSON.parse(e.data).live, connected: true });
      qc.invalidateQueries({ queryKey: DECK_KEY });
      qc.invalidateQueries({ queryKey: SCREEN_KEY }); // 페이지가 바뀌면 '페이지 기본 동작' 글자도 따라간다
      qc.invalidateQueries({ queryKey: ["settings"] });
    });
    es.onerror = () => setState((s) => ({ ...s, connected: false }));
    return () => es.close();
  }, [qc]);
  return <LiveContext.Provider value={state}>{children}</LiveContext.Provider>;
}
