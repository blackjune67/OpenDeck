import React from "react";
import { pageRemovalBlock, pageRemovalScope, removePage } from "../../../domain/pageManagement.js";
import { useT } from "../../../shared/i18n/i18n.jsx";
import ConfirmDialog from "../../../shared/ui/ConfirmDialog.jsx";
import { Icon } from "../../../shared/ui/Icon.jsx";
import { useToast } from "../../../shared/ui/Toast.jsx";

export default function PageActions({ pages, assignments, trash, quickPages, path, page, slot, row, folderName,
  edit, dragging, onInteraction, onAdd, onNavigate }) {
  const t = useT();
  const toast = useToast();
  const [request, setRequest] = React.useState(null);
  const minus = React.useRef(null);
  const focusPage = React.useRef(false);
  const pendingUndo = React.useRef(null);
  const lastRemoval = React.useRef(-Infinity);
  const target = folderName ? t("home.folderPage", { name: folderName, n: page + 1 }) : t("home.homePage", { n: page + 1 });
  const block = pageRemovalBlock(pages, assignments, path, page);
  const busy = !!(dragging || edit.busy || edit.readOnly);
  const address = JSON.stringify([path, page]);
  const current = request && request.address === address && request.pages === pages &&
    request.revision === edit.revision && request.draft === edit.draft && !busy && !block;

  const cancel = () => {
    setRequest(null);
    onInteraction?.(false);
  };
  React.useLayoutEffect(() => {
    if (request && !current) cancel();
    if (request) return () => minus.current?.focus();
  }, [request, current]);

  // The toast belongs to this exact revision of the draft. A save, a subsequent
  // edit, an external revision or leaving the editor also removes its action.
  React.useLayoutEffect(() => {
    const undo = pendingUndo.current;
    pendingUndo.current = null;
    if (focusPage.current) {
      focusPage.current = false;
      minus.current?.closest(".home-pages")?.querySelector("[aria-current]")?.focus();
    }
    if (undo && undo.pages === pages && !edit.busy) {
      return toast(undo.message, "success", { label: t("home.undoPage"), onClick: undo.restore });
    }
  }, [pages, edit.draft, edit.revision, edit.busy]);

  const remove = () => {
    const result = removePage({ pages, assignments, trash, quickPages }, path, page);
    if (!result || busy) return;
    lastRemoval.current = Date.now();
    setRequest(null);
    focusPage.current = true;
    pendingUndo.current = {
      pages: result.change.pages,
      message: t("home.removedPage", { target }),
      restore: () => {
        focusPage.current = true;
        edit.undo();
        onNavigate(path, page, slot);
      },
    };
    edit.apply(result.change);
    onNavigate(path, result.page);
  };
  const ask = event => {
    if (busy || block || request || event.detail > 1 || Date.now() - lastRemoval.current < 400) return;
    const scope = pageRemovalScope(row);
    if (!scope) return remove();
    onInteraction?.(true);
    setRequest({ scope, address, pages, draft: edit.draft, revision: edit.revision });
  };
  const label = t("home.removePage", { target });
  return <>
    <span className="page-actions">
      <button type="button" className="transfer-page is-add" aria-label={t("home.addPage")} title={t("home.addPage")}
              disabled={edit.readOnly} onClick={onAdd}><Icon name="plus" /></button>
      <button type="button" className="transfer-page is-remove" ref={minus}
              aria-label={label} title={block ? t(block) : label} disabled={!!block || busy}
              onClick={ask}><Icon name="minus" /></button>
    </span>
    {current && <ConfirmDialog title={t("home.removePageTitle", { target })} danger focusCancel buttons={[
      { label: t("home.removePageButton"), onClick: remove },
      { label: t("dialog.cancel"), onClick: cancel },
    ]}>
      <p>{t(request.scope.folders && request.scope.buttons ? "home.removeBoth" :
        request.scope.folders ? "home.removeFolders" : "home.removeButtons", request.scope)}</p>
      <p>{t("home.removePageWarning")}</p>
    </ConfirmDialog>}
  </>;
}
