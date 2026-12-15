import { useCallback, useEffect, useState } from "react";
import { useT } from "../../i18n/useT";
import { Group } from "../settings/ui";
import { Switch } from "../settings/Switch";
import { collectors } from "./ipc";
import type { BackgroundSettings, CollectorItem } from "./types";

/** Opt-in refresh with the app closed (Android). Off until the user switches it on. */
export function BackgroundRefreshSection() {
  const t = useT();
  const [settings, setSettings] = useState<BackgroundSettings | null>(null);
  const [items, setItems] = useState<CollectorItem[]>([]);
  const [error, setError] = useState("");
  const load = useCallback(async () => {
    try {
      const [next, list] = await Promise.all([collectors.background(), collectors.list()]);
      setSettings(next);
      setItems(list.filter((item) => item.enabled));
      setError("");
    } catch (reason) {
      setError(String(reason));
    }
  }, []);
  useEffect(() => {
    void Promise.resolve().then(load);
  }, [load]);
  async function change(action: () => Promise<unknown>) {
    try {
      await action();
      await load();
    } catch (reason) {
      setError(String(reason));
    }
  }
  if (!settings?.supported) return null;
  const ios = document.documentElement.dataset.platform === "ios";
  return (
    <section className="space-y-3">
      <h2 className="text-lg font-semibold">{t("collectors.background.title")}</h2>
      <Group>
        <Switch
          label={t("collectors.background.switch")}
          description={t(
            ios ? "collectors.background.descriptionIos" : "collectors.background.description",
          )}
          checked={settings.enabled}
          onChange={(enabled) => void change(() => collectors.setBackground(enabled))}
        />
        {settings.enabled &&
          items.map((item) => (
            <Switch
              key={item.id}
              label={item.name}
              description={item.hasRender ? t("collectors.background.needsApp") : undefined}
              checked={!item.hasRender && !settings.off.includes(item.id)}
              disabled={item.hasRender}
              onChange={(enabled) =>
                void change(() => collectors.setCollectorBackground(item.id, enabled))
              }
            />
          ))}
      </Group>
      {settings.enabled && settings.osBlocked && (
        <p role="status" className="text-sm text-warn">
          {t("collectors.background.osBlocked")}
        </p>
      )}
      {settings.enabled && items.length === 0 && (
        <p className="text-sm text-paper/60">{t("collectors.background.none")}</p>
      )}
      {error && (
        <p role="alert" className="text-sm text-danger">
          {error}
        </p>
      )}
    </section>
  );
}
