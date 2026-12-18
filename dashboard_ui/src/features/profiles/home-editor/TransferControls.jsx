import React from "react";
import { isFolder, reservedSlot } from "../../../domain/folderTransfer.js";
import { useT } from "../../../shared/i18n/i18n.jsx";
import { Icon } from "../../../shared/ui/Icon.jsx";

export default function TransferControls({ pages, assignments, path, page, slot, transfer, onBegin }) {
  const t = useT();
  const [choice, setChoice] = React.useState("");
  const source = path.reduce((rows, [p, i]) => rows[p][i].pages, pages)[page][slot];
  const groups = [];
  const parent = JSON.stringify(path.slice(0, -1));

  function visit(rows, route, label) {
    const isParent = path.length > 0 && JSON.stringify(route) === parent;
    const options = [{ path: route }, ...rows.map((_, page) => ({ path: route, page }))];
    groups.push({ label: isParent ? t("home.parentTarget", { name: label }) : label, options, isParent });
    rows.forEach((row, p) => row.forEach((item, i) => {
      if (!isFolder(item) || item === source || reservedSlot(assignments, route, p, i)) return;
      visit(item.pages, [...route, [p, i]], route.length ? label + " / " + item.name : item.name);
    }));
  }
  visit(pages, [], t("home.root"));
  const selected = groups.flatMap(group => group.options).find(option => JSON.stringify(option) === choice)
    ?? (groups.find(group => group.isParent) ?? groups[0]).options[0];

  return <div className="transfer-controls">
    <label className="transfer-destination"><span className="visually-hidden">{t("home.destination")}</span>
      <span className="picker"><select aria-label={t("home.destination")} value={JSON.stringify(selected)} onChange={e => { onBegin?.(); setChoice(e.target.value); }}>
        {groups.map(({ label, options }) => <optgroup key={JSON.stringify(options[0])} label={label}>
          {options.map(option => {
            const value = JSON.stringify(option);
            return <option key={value} value={value}>
              {label} · {option.page === undefined ? t("home.firstFree") : t("profiles.page") + " " + (option.page + 1)}
            </option>;
          })}
        </optgroup>)}
      </select></span>
    </label>
    <div className="field-row">
      <button type="button" className="btn btn-sm transfer-move" onClick={() => transfer(selected)}><Icon name="arrowRight" />{t("home.move")}</button>
      <button type="button" className="btn btn-sm transfer-copy" onClick={() => transfer(selected, true)}><Icon name="copy" />{t("home.copy")}</button>
    </div>
  </div>;
}
