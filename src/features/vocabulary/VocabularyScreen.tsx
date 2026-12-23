import { useEffect, useState } from "react";
import { appError, useApp } from "../../app/store";
import { useT } from "../../i18n/useT";
import { type VocabWord, vocabulary } from "../../shared/ipc";
import { Screen } from "../../shared/Screen";
import { NavRow } from "../settings/SiteParts";
import { Group, Section, dangerButton, primaryButton, quietButton } from "../settings/ui";
import { type ReviewGrade, reviewWord } from "./leitner";

/** The row in Settings that opens the reader's saved words. */
export function VocabularyLink() {
  const openSheet = useApp((s) => s.openSheet);
  const t = useT();

  return (
    <NavRow
      title={t("settings.vocabulary")}
      note={t("settings.vocabularyNote")}
      onClick={() => openSheet("vocabulary")}
    />
  );
}

/** The words saved from the reader, with a review queue of the ones that are due. */
export function VocabularyScreen() {
  const open = useApp((s) => s.sheet === "vocabulary");
  const closeSheet = useApp((s) => s.closeSheet);
  const parent = useApp((s) => s.sheetParent);
  const reportError = useApp((s) => s.reportError);
  const t = useT();
  const [words, setWords] = useState<VocabWord[] | null>(null);
  const [revealed, setRevealed] = useState(false);
  const [now] = useState(Date.now);

  useEffect(() => {
    if (!open) return;
    let current = true;
    vocabulary
      .list()
      .then((saved) => {
        if (current) setWords(saved);
      })
      .catch((error: unknown) => reportError(appError(error)));
    return () => {
      current = false;
    };
  }, [open, reportError]);

  if (!open || words === null) return null;

  const due = words.filter((word) => word.dueAt <= now);
  const next = due[0];

  const grade = async (kind: ReviewGrade) => {
    if (!next) return;
    const { level, dueAt } = reviewWord(next.level, kind, now);
    setRevealed(false);
    try {
      const updated = await vocabulary.review(next.id, level, dueAt);
      setWords((list) => list?.map((word) => (word.id === updated.id ? updated : word)) ?? null);
    } catch (error) {
      reportError(appError(error));
    }
  };
  const remove = async (id: string) => {
    try {
      await vocabulary.remove(id);
      setWords((list) => list?.filter((word) => word.id !== id) ?? null);
      setRevealed(false);
    } catch (error) {
      reportError(appError(error));
    }
  };

  return (
    <Screen
      title={t("vocabulary.title")}
      subtitle={t("vocabulary.subtitle")}
      closeLabel={t(parent === "settings" ? "common.back" : "settings.close")}
      onClose={closeSheet}
      back={parent === "settings"}
    >
      <div className="flex flex-col gap-8">
        <Section
          title={t("vocabulary.reviewTitle")}
          note={t("vocabulary.dueCount", { count: due.length })}
        >
          <Group>
            {next ? (
              <div className="space-y-3 p-4">
                <p className="text-lg font-semibold">{next.word}</p>
                {revealed ? (
                  <>
                    <p className="whitespace-pre-wrap text-sm">{next.gloss}</p>
                    <div className="flex gap-2">
                      <button
                        type="button"
                        className={quietButton}
                        onClick={() => void grade("again")}
                      >
                        {t("vocabulary.again")}
                      </button>
                      <button
                        type="button"
                        className={primaryButton}
                        onClick={() => void grade("good")}
                      >
                        {t("vocabulary.good")}
                      </button>
                    </div>
                  </>
                ) : (
                  <button type="button" className={quietButton} onClick={() => setRevealed(true)}>
                    {t("vocabulary.reveal")}
                  </button>
                )}
              </div>
            ) : (
              <p className="p-4 text-sm opacity-70">{t("vocabulary.nothingDue")}</p>
            )}
          </Group>
        </Section>
        <Section title={t("vocabulary.title")}>
          <Group>
            {words.length === 0 && (
              <p className="p-4 text-sm opacity-70">{t("vocabulary.empty")}</p>
            )}
            {words.map((word) => (
              <div key={word.id} className="flex items-start justify-between gap-3 p-4">
                <div className="min-w-0">
                  <p className="font-semibold">{word.word}</p>
                  <p className="whitespace-pre-wrap text-sm opacity-80">{word.gloss}</p>
                </div>
                <button type="button" className={dangerButton} onClick={() => void remove(word.id)}>
                  {t("vocabulary.remove")}
                </button>
              </div>
            ))}
          </Group>
        </Section>
      </div>
    </Screen>
  );
}
