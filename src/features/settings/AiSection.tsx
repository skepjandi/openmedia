import { GuideLink } from "../guides/GuideLink";
import { useCallback, useEffect, useState } from "react";
import { appError, useApp } from "../../app/store";
import type { Translate } from "../../i18n/translate";
import { useT } from "../../i18n/useT";
import { PlusIcon } from "../../shared/icons";
import { ai, library, type AiState, type Provider, type ProviderKind } from "../../shared/ipc";
import { secretStoreName } from "../../shared/platform";
import { confirmDelete } from "../confirm/confirmAction";
import { aiLogin, type AiPreset, type LoginProvider } from "../ai/login/ipc";
import { SignInButton } from "../ai/login/SignInButton";
import { ChatGptSignIn } from "../ai/login/ChatGptSignIn";
import { Picker } from "./Picker";
import { CUSTOM_PRESET, isFreeModel } from "./presets";
import { Switch } from "./Switch";
import { Group, Section, field, quietButton } from "./ui";

export interface Draft {
  id?: string;
  presetId: string;
  name: string;
  kind: ProviderKind;
  baseUrl: string;
  model: string;
  hasKey: boolean;
}

const blankDraft = (presets: AiPreset[]): Draft => ({
  presetId: presets[0]?.id ?? CUSTOM_PRESET.id,
  name: presets[0]?.name ?? "",
  kind: presets[0]?.kind ?? "openAiCompatible",
  baseUrl: presets[0]?.baseUrl ?? "",
  model: "",
  hasKey: false,
});

const draftOf = (p: Provider, presets: AiPreset[]): Draft => ({
  id: p.id,
  presetId: presets.find((x) => x.baseUrl === p.baseUrl)?.id ?? CUSTOM_PRESET.id,
  name: p.name,
  kind: p.kind,
  baseUrl: p.baseUrl,
  model: p.model ?? "",
  hasKey: p.hasKey,
});

/** What the command bar can do right now, in the user's words. */
function connectionLine(state: AiState | null, t: Translate): string {
  if (!state || state.providers.length === 0) return t("ai.noProviderYet");
  const active = state.providers.find((p) => p.id === state.activeId);
  if (!active) return t("ai.noProviderActive");
  if (!active.hasKey) return t("ai.providerNoKey", { name: active.name });
  const model = active.model ? ` (${active.model})` : "";
  return t("ai.providerReady", { name: active.name, model });
}

/** Provider logins and API keys. Keys and tokens go to Rust and the secure store and never come back. */
export function AiSection() {
  const [state, setState] = useState<AiState | null>(null);
  const [presets, setPresets] = useState<AiPreset[]>([]);
  const [draft, setDraft] = useState<Draft | null>(null);
  const [error, setError] = useState<string | null>(null);
  const t = useT();

  const reload = useCallback(async () => {
    try {
      setState(await ai.state());
    } catch (e) {
      setError(appError(e));
    }
  }, []);

  useEffect(() => {
    let cancelled = false;
    Promise.all([ai.state(), aiLogin.presets()]).then(
      ([loaded, offered]) => {
        if (cancelled) return;
        setState(loaded);
        setPresets(offered);
      },
      (e: unknown) => !cancelled && setError(appError(e)),
    );
    return () => {
      cancelled = true;
    };
  }, []);

  const makeActive = async (id: string) => {
    await ai.setActive(id).catch((e: unknown) => setError(appError(e)));
    await reload();
  };

  const preview = useApp((s) => s.state?.aiPreview ?? true);
  const setAiPreview = useApp((s) => s.setAiPreview);
  const compactSnapshot = useApp((s) => s.state?.aiCompactSnapshot ?? false);
  const setAiCompactSnapshot = useApp((s) => s.setAiCompactSnapshot);
  const assistantRewriteEnabled = useApp((s) => s.state?.assistantRewrite ?? true);
  const desktop = useApp((s) => s.desktop);

  const removeSavedKey = async (provider: Provider) => {
    const what = `${provider.name} · ${t("ai.apiKey")}`;
    if (!(await confirmDelete(what, t("common.remove"), t))) return;
    await ai.removeKey(provider.id);
    await reload();
  };
  const deleteSavedProvider = async (provider: Provider) => {
    if (!(await confirmDelete(provider.name, t("common.delete"), t))) return;
    await ai.deleteProvider(provider.id);
    await reload();
  };

  return (
    <Section
      title={desktop ? t("ai.title") : undefined}
      note={t("ai.note", { store: secretStoreName() })}
      collapseId="settings.assistant"
    >
      <p className="px-1 pb-2 text-[13px] leading-snug text-paper/60">{connectionLine(state, t)}</p>
      <div className="pb-3">
        <GuideLink slug="connect-ai" />
      </div>
      <ChatGptSignIn onChanged={reload} />
      {state && state.providers.length > 0 && (
        <Group>
          {state.providers.map((p) => (
            <div key={p.id} className="flex items-center gap-3 px-4 py-3">
              <button
                type="button"
                aria-label={t("ai.use", { name: p.name })}
                aria-pressed={state.activeId === p.id}
                onClick={() => void makeActive(p.id)}
                className={`grid size-5 shrink-0 place-items-center rounded-full border ${state.activeId === p.id ? "border-accent" : "border-paper/30"}`}
              >
                {state.activeId === p.id && <span className="size-2.5 rounded-full bg-accent" />}
              </button>
              <div className="min-w-0 flex-1">
                <div className="truncate text-base font-medium">{p.name}</div>
                <div className="truncate text-sm text-paper/55">
                  {p.hasKey ? t("ai.keySaved") : t("ai.noKey")}
                  {p.model ? ` · ${p.model}` : ""}
                </div>
              </div>
              <button
                type="button"
                className={quietButton}
                onClick={() => setDraft(draftOf(p, presets))}
              >
                {t("common.edit")}
              </button>
              {p.hasKey && (
                <button
                  type="button"
                  className={quietButton}
                  onClick={() =>
                    void removeSavedKey(p).catch((e: unknown) => setError(appError(e)))
                  }
                >
                  {t("common.remove")}
                </button>
              )}
              <button
                type="button"
                className={quietButton}
                onClick={() =>
                  void deleteSavedProvider(p).catch((e: unknown) => setError(appError(e)))
                }
              >
                {t("common.delete")}
              </button>
            </div>
          ))}
        </Group>
      )}

      {draft ? (
        <ProviderForm
          key={draft.id ?? "new"}
          initial={draft}
          presets={presets}
          onClose={() => setDraft(null)}
          onChanged={reload}
        />
      ) : (
        <button
          type="button"
          onClick={() => setDraft(blankDraft(presets))}
          className="mt-3 flex items-center gap-2 px-1 py-1 text-sm font-medium text-accent"
        >
          <PlusIcon /> {t("ai.addProvider")}
        </button>
      )}
      {error && !draft && <p className="mt-2 px-1 text-sm text-accent">{error}</p>}

      <div className="mt-4">
        <Group>
          <Switch
            label={t("rewrite.switch")}
            description={t("rewrite.switchNote")}
            checked={assistantRewriteEnabled}
            onChange={(enabled) =>
              void library
                .setAssistantRewrite(enabled)
                .then(() => useApp.getState().load())
                .catch((e: unknown) => setError(appError(e)))
            }
          />
          <Switch
            label={t("ai.previewToggle")}
            description={t("ai.previewNote")}
            checked={preview}
            onChange={(on) => void setAiPreview(on)}
          />
          <Switch
            label={t("ai.compactSnapshotToggle")}
            description={t("ai.compactSnapshotNote")}
            checked={compactSnapshot}
            onChange={(on) => void setAiCompactSnapshot(on)}
          />
        </Group>
      </div>

      <details className="mt-4 rounded-2xl border border-hair bg-paper/[0.04] px-4 py-3 text-sm text-paper/70">
        <summary className="cursor-pointer font-medium text-paper">{t("ai.whereToGetKey")}</summary>
        <ul className="mt-2 flex list-disc flex-col gap-1.5 ps-5">
          <li>{t("ai.openrouter")}</li>
          <li>{t("ai.opencode")}</li>
          <li>{t("ai.local")}</li>
        </ul>
        <p className="mt-2 text-xs text-paper/50">{t("ai.pricingNote")}</p>
      </details>
    </Section>
  );
}

interface FormProps {
  initial: Draft;
  presets: AiPreset[];
  onClose: () => void;
  onChanged: () => Promise<void>;
}

export function ProviderForm({ initial, presets, onClose, onChanged }: FormProps) {
  const [draft, setDraft] = useState(initial);
  const [key, setKey] = useState("");
  const [showKey, setShowKey] = useState(false);
  const [replacing, setReplacing] = useState(!initial.hasKey);
  const [models, setModels] = useState<string[]>([]);
  const [note, setNote] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const t = useT();

  const patch = (change: Partial<Draft>) => {
    setNote(null);
    setDraft((d) => ({ ...d, ...change }));
  };

  const choosePreset = (id: string) => {
    const preset = presets.find((p) => p.id === id);
    if (preset) {
      patch({ presetId: id, name: preset.name, kind: preset.kind, baseUrl: preset.baseUrl });
      return;
    }
    patch({
      presetId: CUSTOM_PRESET.id,
      name: t(CUSTOM_PRESET.labelKey),
      kind: "openAiCompatible",
      baseUrl: "",
    });
  };

  /** Saves the settings, then the key if one was typed; returns the provider id. */
  const persist = async (): Promise<string> => {
    const saved = await ai.saveProvider({
      id: draft.id,
      name: draft.name,
      kind: draft.kind,
      baseUrl: draft.baseUrl,
      model: draft.model || null,
    });
    if (key) {
      await ai.setKey(saved.id, key);
      setKey("");
      setReplacing(false);
      setDraft((d) => ({ ...d, id: saved.id, hasKey: true }));
    } else {
      setDraft((d) => ({ ...d, id: saved.id }));
    }
    await onChanged();
    return saved.id;
  };

  const run = async (action: () => Promise<void>) => {
    setBusy(true);
    setNote(null);
    try {
      await action();
    } catch (e) {
      setNote(appError(e));
    } finally {
      setBusy(false);
    }
  };

  const test = () =>
    run(async () => {
      const id = await persist();
      const found = await ai.test(id);
      setModels(found);
      setNote(t("ai.connected", { count: found.length }));
    });

  const signIn = (login: LoginProvider, name: string) =>
    run(async () => {
      const id = await persist();
      await aiLogin.oauthLogin(id, login);
      setReplacing(false);
      setDraft((d) => ({ ...d, id, hasKey: true }));
      await onChanged();
      setNote(t("ai.signedIn", { name }));
    });

  const save = () =>
    run(async () => {
      await persist();
      onClose();
    });

  const remove = async () => {
    const { id } = draft;
    if (!id || !(await confirmDelete(draft.name, t("common.delete"), t))) return;
    await run(async () => {
      await ai.deleteProvider(id);
      await onChanged();
      onClose();
    });
  };

  const removeKey = async () => {
    const { id } = draft;
    const what = `${draft.name} · ${t("ai.apiKey")}`;
    if (!id || !(await confirmDelete(what, t("common.remove"), t))) return;
    await run(async () => {
      await ai.removeKey(id);
      setDraft((d) => ({ ...d, hasKey: false }));
      setReplacing(true);
      await onChanged();
    });
  };

  const preset = presets.find((p) => p.id === draft.presetId);
  const login = preset?.login ?? null;
  const placeholder = draft.presetId === CUSTOM_PRESET.id ? CUSTOM_PRESET.placeholder : "https://…";

  return (
    <div className="mt-3 flex flex-col gap-3 rounded-2xl border border-hair bg-paper/[0.04] p-4">
      {!initial.id && (
        <Picker
          label={t("ai.providerLabel")}
          value={draft.presetId}
          options={[
            ...presets.map((p) => ({ value: p.id, label: p.name })),
            { value: CUSTOM_PRESET.id, label: t(CUSTOM_PRESET.labelKey) },
          ]}
          onChange={choosePreset}
        />
      )}
      <input
        aria-label={t("ai.providerName")}
        className={field}
        placeholder={t("ai.namePlaceholder")}
        maxLength={30}
        value={draft.name}
        onChange={(e) => patch({ name: e.target.value })}
      />
      <input
        aria-label={t("ai.baseUrl")}
        className={field}
        autoCapitalize="none"
        autoCorrect="off"
        inputMode="url"
        placeholder={placeholder}
        value={draft.baseUrl}
        onChange={(e) => patch({ baseUrl: e.target.value })}
      />

      {login && preset && (
        <SignInButton
          name={preset.name}
          busy={busy}
          onSignIn={() => void signIn(login, preset.name)}
        />
      )}

      {replacing ? (
        <div className="flex items-center gap-2">
          <input
            aria-label={t("ai.apiKey")}
            className={field}
            type={showKey ? "text" : "password"}
            autoCapitalize="none"
            autoCorrect="off"
            autoComplete="off"
            spellCheck={false}
            placeholder={t("ai.apiKey")}
            value={key}
            onChange={(e) => {
              setNote(null);
              setKey(e.target.value);
            }}
          />
          <button type="button" className={quietButton} onClick={() => setShowKey((v) => !v)}>
            {showKey ? t("ai.hide") : t("ai.show")}
          </button>
        </div>
      ) : (
        <div className="flex items-center justify-between gap-2 text-sm text-paper/70">
          <span>{t("ai.keyInStore", { store: secretStoreName() })}</span>
          <span className="flex gap-2">
            <button type="button" className={quietButton} onClick={() => setReplacing(true)}>
              {t("ai.replace")}
            </button>
            <button
              type="button"
              className={quietButton}
              disabled={busy}
              onClick={() => void removeKey()}
            >
              {t("common.remove")}
            </button>
          </span>
        </div>
      )}

      {models.length > 0 ? (
        <Picker
          label={t("ai.model")}
          value={draft.model}
          options={[
            { value: "", label: t("ai.chooseModel") },
            ...models.map((m) => ({
              value: m,
              label: m,
              tag: isFreeModel(draft.baseUrl, m) ? t("ai.modelFree") : undefined,
            })),
          ]}
          search={{ placeholder: t("ai.searchModels"), empty: t("ai.noModelMatch") }}
          onChange={(model) => patch({ model })}
        />
      ) : (
        <input
          aria-label={t("ai.model")}
          className={field}
          autoCapitalize="none"
          autoCorrect="off"
          placeholder={t("ai.modelPlaceholder")}
          value={draft.model}
          onChange={(e) => patch({ model: e.target.value })}
        />
      )}

      {note && <p className="text-sm text-accent">{note}</p>}

      <div className="flex flex-wrap gap-2">
        <button type="button" className={quietButton} disabled={busy} onClick={() => void test()}>
          {t("ai.testConnection")}
        </button>
        <button
          type="button"
          disabled={busy}
          onClick={() => void save()}
          className="rounded-full bg-accent px-5 py-2 text-sm font-semibold text-on-accent"
        >
          {t("common.save")}
        </button>
        <button type="button" className={quietButton} onClick={onClose}>
          {t("common.cancel")}
        </button>
        {draft.id && (
          <button
            type="button"
            className={`${quietButton} ms-auto text-danger`}
            disabled={busy}
            onClick={() => void remove()}
          >
            {t("common.delete")}
          </button>
        )}
      </div>
    </div>
  );
}
