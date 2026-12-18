import React from "react";
import * as en from "./en.js";
import * as ko from "./ko.js";

// 웹 대시보드의 화면 언어. 장치 설정(config.json 의 ui_lang)과는 별개로 이 브라우저에만 저장된다.
export const LANG_KEY = "opendeck.lang";
// 이름을 바꾸기 전(agentdeck) 키. 처음 열 때 새 키로 옮기고 지운다.
export const OLD_LANG_KEY = "agentdeck.lang";

// 저장된 언어("ko" | "en" | null). 새 키가 없으면 옛 키 값을 새 키로 옮기고, 옛 키는 어느 쪽이든 지운다.
export function storedLang(storage) {
  let v = storage.getItem(LANG_KEY);
  const old = storage.getItem(OLD_LANG_KEY);
  if (old !== null) {
    if (v === null && (old === "ko" || old === "en")) {
      storage.setItem(LANG_KEY, old);
      v = old;
    }
    storage.removeItem(OLD_LANG_KEY);
  }
  return v === "ko" || v === "en" ? v : null;
}
export const LANGS = [
  { id: "ko", label: "한국어" },
  { id: "en", label: "English" },
];

function translateError(msg, lang) {
  if (lang !== "ko" || typeof msg !== "string") return msg;
  for (const [re, fn] of ko.ERRORS) {
    const m = msg.match(re);
    if (m) return fn(m, (inner) => translateError(inner, "ko"));
  }
  return msg;
}

const fill = (s, vars) => (vars ? s.replace(/\{(\w+)\}/g, (_, k) => (k in vars ? String(vars[k]) : `{${k}}`)) : s);

// "dashboard_web.port" -> "Dashboard web port"
export const readable = (key) => {
  const s = String(key).replace(/[._]+/g, " ").trim();
  return s.charAt(0).toUpperCase() + s.slice(1);
};

export function makeT(lang) {
  const L = lang === "ko" ? ko : en;
  const dict = L.MESSAGES;
  const t = (key, vars) => fill(dict[key] ?? en.MESSAGES[key] ?? key, vars);
  t.lang = lang;
  t.action = (id, fallback) => (lang === "ko" && ko.ACTIONS[id]) || fallback;
  t.actionWithArg = (id, label, arg) => {
    const tpl = L.ACTION_ARG[id];
    return tpl ? fill(tpl, { arg }) : fill(dict["action.withArg"], { label, arg });
  };
  t.rotation = (id, fallback) => L.ROTATION[id] || fallback;
  // 물리 버튼·노브를 말하는 문구: D200X(extra_inputs === true)일 때만 원래 키, 그 밖(D200, 모델 모름)은 "키"만 말하는 `${key}.d200`
  t.inputs = (key, extra, vars) => t(extra === true ? key : `${key}.d200`, vars);
  t.group = (g) => (lang === "ko" && ko.GROUPS[g]) || readable(g);
  t.setting = (path) => L.SETTINGS[path] || readable(path);
  t.help = (path) => L.HELP[path] || "";
  t.tab = (id) => L.TABS[id]?.[0] || t.group(id);
  t.tabDesc = (id) => L.TABS[id]?.[1] || "";
  t.field = (parent, f) => L.FIELDS[`${parent}.${f}`] || readable(f);
  t.option = (path, o) => L.OPTIONS[path]?.[o] ?? String(o);
  t.error = (msg) => translateError(msg, lang);
  return t;
}

function initialLang() {
  try {
    const v = storedLang(window.localStorage);
    if (v) return v;
  } catch {
    // 저장소를 쓸 수 없으면 브라우저 언어로
  }
  const nav = (typeof navigator !== "undefined" && navigator.language) || "";
  return nav.toLowerCase().startsWith("ko") ? "ko" : "en";
}

const LangContext = React.createContext({ lang: "en", setLang: () => {}, t: makeT("en") });

export function LangProvider({ children }) {
  const [lang, setLangState] = React.useState(initialLang);
  const t = React.useMemo(() => makeT(lang), [lang]);
  React.useEffect(() => {
    document.documentElement.lang = lang;
  }, [lang]);
  const setLang = React.useCallback((v) => {
    setLangState(v);
    try {
      window.localStorage.setItem(LANG_KEY, v);
    } catch {
      // 저장하지 못해도 이번 화면에서는 바뀐다
    }
  }, []);
  const value = React.useMemo(() => ({ lang, setLang, t }), [lang, setLang, t]);
  return <LangContext.Provider value={value}>{children}</LangContext.Provider>;
}

export const useLang = () => React.useContext(LangContext);
export const useT = () => React.useContext(LangContext).t;

export function LangSwitch() {
  const { lang, setLang, t } = useLang();
  return (
    <div className="seg lang-switch" role="group" aria-label={t("nav.language")}>
      {LANGS.map((l) => (
        <button key={l.id} type="button" lang={l.id} aria-pressed={lang === l.id}
                className={lang === l.id ? "is-selected" : ""} onClick={() => setLang(l.id)}>
          {l.label}
        </button>
      ))}
    </div>
  );
}
