import React from "react";
import { useT } from "../i18n/i18n.jsx";

// 대시보드 화면 모드. "auto"는 Mac(OS) 설정을 따른다. 기기 화면과 config.json에는 영향이 없다.
// index.html의 첫 스크립트가 같은 키를 읽어 첫 그림 전에 <html data-theme>를 정한다 (깜빡임 방지).
export const THEME_KEY = "opendeck.theme";
export const THEMES = ["auto", "dark", "light"];

export function readTheme() {
  try {
    const v = window.localStorage.getItem(THEME_KEY);
    if (THEMES.includes(v)) return v;
  } catch {
    // 저장소를 쓸 수 없으면 자동
  }
  return "auto";
}

export function applyTheme(theme) {
  const root = document.documentElement;
  if (theme === "dark" || theme === "light") root.dataset.theme = theme;
  else delete root.dataset.theme;
}

export function useTheme() {
  const [theme, setThemeState] = React.useState(readTheme);
  React.useEffect(() => applyTheme(theme), [theme]);
  const setTheme = React.useCallback((v) => {
    setThemeState(v);
    try {
      window.localStorage.setItem(THEME_KEY, v);
    } catch {
      // 저장하지 못해도 이번 화면에서는 바뀐다
    }
  }, []);
  return [theme, setTheme];
}

export function ThemeSwitch() {
  const t = useT();
  const [theme, setTheme] = useTheme();
  return (
    <div className="seg theme-switch" role="group" aria-label={t("theme.label")}>
      {THEMES.map((id) => (
        <button key={id} type="button" aria-pressed={theme === id}
                className={theme === id ? "is-selected" : ""} onClick={() => setTheme(id)}>
          {t(`theme.${id}`)}
        </button>
      ))}
    </div>
  );
}
