import { useEffect, useState } from "react";
import { useT } from "../../i18n/useT";
import {
  identity,
  vault,
  type Identity,
  type IdentityFormField,
  type IdentityPick,
} from "../../shared/ipc";
import { confirmDelete } from "../confirm/confirmAction";

type DetailField = Exclude<keyof Identity, "id" | "label">;

const DETAIL_FIELDS: DetailField[] = [
  "firstName",
  "lastName",
  "email",
  "phone",
  "company",
  "address1",
  "address2",
  "city",
  "region",
  "postal",
  "country",
];

const EMPTY: Omit<Identity, "id"> = {
  label: "",
  firstName: "",
  lastName: "",
  email: "",
  phone: "",
  company: "",
  address1: "",
  address2: "",
  city: "",
  region: "",
  postal: "",
  country: "",
};

type Stage =
  | { name: "list" }
  | { name: "editing"; draft: Identity | null }
  | { name: "fields"; chosen: Identity; sample: boolean; fields: IdentityFormField[] };

/** Fills saved details, or made-up sample data, into the form in front of the person. */
export function IdentityPanel({
  url,
  onFilled,
  onCancel,
  onError,
}: {
  url: string;
  onFilled: (count: number) => void;
  onCancel: () => void;
  onError: (error: unknown) => void;
}) {
  const t = useT();
  const [unlocked, setUnlocked] = useState(false);
  const [saved, setSaved] = useState<Identity[]>([]);
  const [stage, setStage] = useState<Stage>({ name: "list" });
  const [picks, setPicks] = useState<Set<number>>(new Set());
  const [notice, setNotice] = useState<string | null>(null);

  useEffect(() => {
    let active = true;
    vault
      .unlock(t("identity.unlockReason"))
      .then(async (ok) => {
        if (!ok) return onCancel();
        const list = await identity.list();
        if (active) {
          setSaved(list);
          setUnlocked(true);
        }
      })
      .catch(onError);
    return () => {
      active = false;
      void vault.lock().catch(() => {});
    };
    // The panel opens once for one page; the unlock is requested once.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const reload = async () => setSaved(await identity.list());

  const detect = async (chosen: Identity, sample: boolean) => {
    try {
      const fields = await identity.detect(url);
      if (!fields.length) return setNotice(t("identity.noForm"));
      setPicks(new Set(fields.map((_, i) => i)));
      setStage({ name: "fields", chosen, sample, fields });
    } catch (error) {
      if (error === "page-not-secure") return setNotice(t("identity.notSecure"));
      onError(error);
    }
  };

  const fillPicked = async (chosen: Identity, fields: IdentityFormField[]) => {
    const chosenPicks: IdentityPick[] = fields
      .filter((_, i) => picks.has(i))
      .map((field) => ({ index: field.index, kind: field.kind }));
    try {
      onFilled(await identity.fill(url, chosen, chosenPicks));
    } catch (error) {
      onError(error);
    }
  };

  const saveDraft = async (draft: Identity) => {
    const label = draft.label.trim() || `${draft.firstName} ${draft.lastName}`.trim();
    try {
      await identity.save({ ...draft, label });
      await reload();
      setStage({ name: "list" });
    } catch (error) {
      onError(error);
    }
  };

  const remove = async (entry: Identity, name: string) => {
    if (!(await confirmDelete(name, t("common.delete"), t))) return;
    try {
      await identity.remove(entry.id);
      await reload();
    } catch (error) {
      onError(error);
    }
  };

  if (!unlocked) return null;

  if (stage.name === "editing") {
    const draft = stage.draft ?? { ...EMPTY, id: crypto.randomUUID() };
    return (
      <form
        className="mt-2 flex flex-col gap-2 border-t border-hair pt-2"
        onSubmit={(event) => {
          event.preventDefault();
          void saveDraft(draft);
        }}
      >
        <label className="flex flex-col gap-1 text-xs text-paper/70">
          {t("identity.setName")}
          <input
            className="rounded-lg bg-paper/[0.08] px-2 py-1 text-xs text-paper"
            value={draft.label}
            onChange={(event) =>
              setStage({ name: "editing", draft: { ...draft, label: event.target.value } })
            }
          />
        </label>
        {DETAIL_FIELDS.map((field) => (
          <label key={field} className="flex flex-col gap-1 text-xs text-paper/70">
            {t(`identity.kind.${field}`)}
            <input
              className="rounded-lg bg-paper/[0.08] px-2 py-1 text-xs text-paper"
              value={draft[field]}
              onChange={(event) =>
                setStage({
                  name: "editing",
                  draft: { ...draft, [field]: event.target.value },
                })
              }
            />
          </label>
        ))}
        <div className="flex gap-2">
          <button type="submit" className="rounded-lg px-3 py-2 text-sm">
            {t("identity.save")}
          </button>
          <button
            type="button"
            className="rounded-lg px-3 py-2 text-sm"
            onClick={() => setStage({ name: "list" })}
          >
            {t("common.cancel")}
          </button>
        </div>
      </form>
    );
  }

  if (stage.name === "fields") {
    return (
      <div className="mt-2 flex flex-col gap-2 border-t border-hair pt-2">
        <p className="text-xs text-paper/70">{t("identity.fields")}</p>
        {stage.sample && <p className="text-xs text-paper/50">{t("identity.sampleNote")}</p>}
        {stage.fields.map((field, i) => (
          <label key={field.index} className="flex items-center gap-2 text-xs text-paper/80">
            <input
              type="checkbox"
              checked={picks.has(i)}
              onChange={(event) => {
                const next = new Set(picks);
                if (event.target.checked) next.add(i);
                else next.delete(i);
                setPicks(next);
              }}
            />
            {field.label || t(`identity.kind.${field.kind}`)}
          </label>
        ))}
        <div className="flex gap-2">
          <button
            type="button"
            className="rounded-lg px-3 py-2 text-sm"
            onClick={() => void fillPicked(stage.chosen, stage.fields)}
          >
            {t("identity.fill")}
          </button>
          <button
            type="button"
            className="rounded-lg px-3 py-2 text-sm"
            onClick={() => setStage({ name: "list" })}
          >
            {t("common.back")}
          </button>
        </div>
      </div>
    );
  }

  return (
    <div className="mt-2 flex flex-col gap-1 border-t border-hair pt-2">
      {saved.length ? (
        saved.map((entry) => {
          const name = entry.label || `${entry.firstName} ${entry.lastName}`.trim();
          return (
            <div key={entry.id} className="flex items-center gap-2">
              <button
                type="button"
                className="min-w-0 flex-1 truncate text-start text-xs"
                onClick={() => void detect(entry, false)}
              >
                {name}
              </button>
              <button
                type="button"
                className="rounded-lg px-2 py-1 text-xs"
                onClick={() => setStage({ name: "editing", draft: entry })}
              >
                {t("common.edit")}
              </button>
              <button
                type="button"
                className="rounded-lg px-2 py-1 text-xs"
                onClick={() => void remove(entry, name)}
              >
                {t("common.delete")}
              </button>
            </div>
          );
        })
      ) : (
        <p className="text-xs text-paper/60">{t("identity.empty")}</p>
      )}
      <button
        type="button"
        className="rounded-lg px-2 py-1 text-start text-xs"
        onClick={() => setStage({ name: "editing", draft: null })}
      >
        {t("identity.new")}
      </button>
      <button
        type="button"
        className="rounded-lg px-2 py-1 text-start text-xs"
        onClick={() =>
          void identity
            .sample()
            .then((sample) => detect(sample, true))
            .catch(onError)
        }
      >
        {t("identity.sample")}
      </button>
      {notice && <p className="text-xs text-paper/60">{notice}</p>}
      <button type="button" className="rounded-lg px-2 py-1 text-start text-xs" onClick={onCancel}>
        {t("common.cancel")}
      </button>
    </div>
  );
}
