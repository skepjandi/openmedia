const MAX_PHRASE_CHARS = 120;
const MAX_SENTENCE_CHARS = 400;

export interface WordAtOffset {
  word: string;
  start: number;
  end: number;
}

export function wordAt(text: string, offset: number, locale: string): WordAtOffset | null {
  const segmenter = new Intl.Segmenter(locale, { granularity: "word" });
  for (const { segment, index, isWordLike } of segmenter.segment(text)) {
    if (offset < index || offset >= index + segment.length) continue;
    return isWordLike ? { word: segment, start: index, end: index + segment.length } : null;
  }
  return null;
}

/** The sentence holding `offset`, or null when it is too long for the gloss request. */
export function sentenceAt(text: string, offset: number, locale: string): string | null {
  const segmenter = new Intl.Segmenter(locale, { granularity: "sentence" });
  for (const { segment, index } of segmenter.segment(text)) {
    if (offset < index || offset >= index + segment.length) continue;
    const sentence = segment.replace(/\s+/g, " ").trim();
    return sentence.length <= MAX_SENTENCE_CHARS ? sentence : null;
  }
  return null;
}

/** A selected phrase, or null when it is empty or too long to gloss. */
export function phraseFromSelection(selected: string): string | null {
  const phrase = selected.replace(/\s+/g, " ").trim();
  return phrase.length > 0 && phrase.length <= MAX_PHRASE_CHARS ? phrase : null;
}
