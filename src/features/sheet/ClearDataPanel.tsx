import { useState } from "react";
import { useT } from "../../i18n/useT";
import { pageTools, type ClearCapabilities, type DataKind } from "../../shared/ipc";
import { Segmented } from "../settings/Segmented";
import {
  ALL_DATA_KINDS,
  buildRequest,
  defaultScope,
  rangeChoices,
  scopeChoices,
  touchesSignIns,
  type ClearRange,
  type ClearScope,
} from "./clearData";

const KIND_KEYS = {
  cache: "pageTools.clearCache",
  cookies: "pageTools.clearCookies",
  storage: "pageTools.clearStorage",
} as const;

const RANGE_KEYS = {
  all: "pageTools.clearRangeAll",
  day: "pageTools.clearRangeDay",
  week: "pageTools.clearRangeWeek",
  month: "pageTools.clearRangeMonth",
} as const;

export function ClearDataPanel({
  caps,
  site,
  onCancel,
  onCleared,
  onError,
}: {
  caps: ClearCapabilities;
  site: string | null;
  onCancel: () => void;
  onCleared: () => void;
  onError: (error: unknown) => void;
}) {
  const t = useT();
  const scopes = scopeChoices(caps).filter((scope) => scope === "all" || site !== null);
  const [scope, setScope] = useState<ClearScope>(() => defaultScope(caps, site !== null));
  const [kinds, setKinds] = useState<DataKind[]>([...ALL_DATA_KINDS]);
  const [range, setRange] = useState<ClearRange>("all");
  const ranges = rangeChoices(caps, scope);
  const effectiveRange = ranges.includes(range) ? range : "all";

  return (
    <div role="alert" className="mt-1 rounded-xl bg-paper/[0.05] px-3 py-2">
      <p className="text-xs leading-snug text-paper/80">
        {scope === "site" && site
          ? t("pageTools.clearDataConfirm", { site })
          : t("pageTools.clearAllConfirm")}
      </p>
      {caps.chooseKinds && (
        <fieldset className="mt-2">
          <legend className="pb-1 text-xs text-paper/70">{t("pageTools.clearKinds")}</legend>
          {ALL_DATA_KINDS.map((kind) => (
            <label key={kind} className="flex items-center gap-2 py-1 text-xs text-paper/80">
              <input
                type="checkbox"
                checked={kinds.includes(kind)}
                onChange={() =>
                  setKinds((current) =>
                    ALL_DATA_KINDS.filter((item) =>
                      item === kind ? !current.includes(item) : current.includes(item),
                    ),
                  )
                }
              />
              {t(KIND_KEYS[kind])}
            </label>
          ))}
        </fieldset>
      )}
      {scopes.length > 1 && (
        <div className="mt-2">
          <Segmented
            label={t("pageTools.clearScope")}
            value={scope}
            options={scopes.map((item) => ({
              value: item,
              label: t(item === "site" ? "pageTools.clearThisSite" : "pageTools.clearAllSites"),
            }))}
            onChange={setScope}
          />
        </div>
      )}
      {ranges.length > 1 && (
        <label className="mt-2 flex items-center justify-between gap-2 text-xs text-paper/80">
          {t("pageTools.clearRange")}
          <select
            value={effectiveRange}
            onChange={(event) => setRange(event.target.value as ClearRange)}
            className="rounded-lg bg-paper/[0.08] px-2 py-1 text-xs text-paper"
          >
            {ranges.map((item) => (
              <option key={item} value={item}>
                {t(RANGE_KEYS[item])}
              </option>
            ))}
          </select>
        </label>
      )}
      {scopes.length === 1 && (
        <p className="mt-2 text-xs leading-snug text-paper/60">
          {t(scopes[0] === "all" ? "pageTools.clearAllOnlyNote" : "pageTools.clearSiteOnlyNote")}
        </p>
      )}
      {touchesSignIns(kinds) && (
        <p className="mt-2 text-xs leading-snug text-warning">{t("pageTools.clearSignOutNote")}</p>
      )}
      <p className="mt-1 text-xs leading-snug text-paper/60">{t("pageTools.clearReloadNote")}</p>
      <div className="mt-2 flex justify-end gap-1">
        <button
          type="button"
          onClick={onCancel}
          className="rounded-full px-3 py-1.5 text-sm text-paper/70 active:bg-paper/[0.08]"
        >
          {t("common.cancel")}
        </button>
        <button
          type="button"
          disabled={kinds.length === 0}
          onClick={() =>
            pageTools
              .clearBrowsingData(
                buildRequest({
                  caps,
                  scope,
                  site,
                  kinds,
                  range: effectiveRange,
                  nowSeconds: Math.floor(Date.now() / 1000),
                }),
              )
              .then(onCleared)
              .catch(onError)
          }
          className="rounded-full px-3 py-1.5 text-sm font-medium text-warning active:bg-paper/[0.08] disabled:opacity-30"
        >
          {t("pageTools.clearDataAction")}
        </button>
      </div>
    </div>
  );
}
