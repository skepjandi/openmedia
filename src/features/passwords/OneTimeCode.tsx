import { useEffect, useRef, useState } from "react";
import { useT } from "../../i18n/useT";
import { vault, type VaultCode } from "../../shared/ipc";

/** Asks for the next code this long after the period ends, so the clock has turned over. */
const REFRESH_MARGIN_MS = 250;

/** A login's one-time code, refreshed as each period ends. */
export function OneTimeCode({
  id,
  onFailure,
}: {
  id: string;
  onFailure: (failure: unknown) => void;
}) {
  const t = useT();
  const [code, setCode] = useState<{ value: VaultCode; fetchedAt: number } | null>(null);
  const [now, setNow] = useState(() => Date.now());
  const report = useRef(onFailure);

  useEffect(() => {
    report.current = onFailure;
  });

  useEffect(() => {
    let cancelled = false;
    let timer: number | undefined;
    const load = async () => {
      try {
        const value = await vault.totpCode(id);
        if (cancelled) return;
        const fetchedAt = Date.now();
        setCode({ value, fetchedAt });
        setNow(fetchedAt);
        timer = window.setTimeout(() => void load(), value.remaining * 1000 + REFRESH_MARGIN_MS);
      } catch (failure) {
        if (!cancelled) report.current(failure);
      }
    };
    void load();
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [id]);

  useEffect(() => {
    const tick = window.setInterval(() => setNow(Date.now()), 1000);
    return () => window.clearInterval(tick);
  }, []);

  if (code === null) return null;
  const seconds = Math.max(0, code.value.remaining - Math.floor((now - code.fetchedAt) / 1000));
  return (
    <div className="flex flex-wrap items-baseline gap-3">
      <code className="rounded-lg bg-paper/[0.06] px-3 py-2 text-lg font-semibold tracking-widest select-all">
        {code.value.code}
      </code>
      <span className="text-sm text-paper/55">{t("passwords.codeSeconds", { seconds })}</span>
    </div>
  );
}
