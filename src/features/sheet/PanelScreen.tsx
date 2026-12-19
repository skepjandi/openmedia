import { useRef, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { useT } from "../../i18n/useT";
import { HelpTip } from "../../shared/HelpTip";
import { Screen } from "../../shared/Screen";
import { useModalFocus } from "../../shared/useModalFocus";

interface PanelScreenProps {
  title: string;
  onBack: () => void;
  /** What this tool does, in plain words: shown from an info button beside the title. */
  help?: string;
  children: ReactNode;
}

/**
 * A full-screen sub-view of the command sheet. The sheet is frosted glass, and a `backdrop-filter`
 * or `transform` makes `position: fixed` children measure against the sheet instead of the
 * screen, so the page is portaled to the body to cover the whole screen.
 */
export function PanelScreen({ title, onBack, help, children }: PanelScreenProps) {
  const t = useT();
  const root = useRef<HTMLDivElement>(null);
  useModalFocus(root);
  return createPortal(
    <div
      ref={root}
      role="dialog"
      aria-modal="true"
      aria-label={title}
      className="fixed inset-0 z-[100]"
    >
      <Screen
        title={title}
        closeLabel={t("common.back")}
        onClose={onBack}
        back
        headerAction={help ? <HelpTip title={title}>{help}</HelpTip> : undefined}
      >
        {children}
      </Screen>
    </div>,
    document.body,
  );
}
