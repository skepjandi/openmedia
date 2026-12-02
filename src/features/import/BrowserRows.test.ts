import { createElement, isValidElement, type ReactElement, type ReactNode } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it, vi } from "vitest";
import type { DetectedBrowser, FolderChoice } from "../../shared/ipc";
import { DetectedRows, FolderRows } from "./BrowserRows";

vi.mock("../../i18n/useT", () => ({
  useT: () => (key: string, params?: Record<string, string>) =>
    params?.browser ? `${key}:${params.browser}` : key,
}));

interface Host {
  type: string;
  props: Record<string, unknown>;
  children: (Host | string)[];
}

/** Resolves hook-free function components down to host elements so clicks can be simulated. */
function expand(node: ReactNode): (Host | string)[] {
  if (node === null || node === undefined || typeof node === "boolean") return [];
  if (typeof node === "string" || typeof node === "number") return [String(node)];
  if (Array.isArray(node)) return node.flatMap(expand);
  if (!isValidElement(node)) return [];
  const element = node as ReactElement<{ children?: ReactNode }>;
  if (typeof element.type === "function") {
    const render = element.type as (props: unknown) => ReactNode;
    return expand(render(element.props));
  }
  if (typeof element.type !== "string") return expand(element.props.children);
  return [
    {
      type: element.type,
      props: element.props as Record<string, unknown>,
      children: expand(element.props.children),
    },
  ];
}

function buttons(nodes: (Host | string)[]): Host[] {
  return nodes.flatMap((node) =>
    typeof node === "string"
      ? []
      : [...(node.type === "button" ? [node] : []), ...buttons(node.children)],
  );
}

const text = (host: Host): string =>
  host.children.map((child) => (typeof child === "string" ? child : text(child))).join("");

const click = (host: Host) => (host.props.onClick as () => void)();

const profile = (id: string, name: string) => ({ id, name });
const dia: DetectedBrowser = {
  id: "dia",
  name: "Dia",
  profiles: [profile("Default", "Person 1"), profile("Profile 1", "Work")],
};
const chrome: DetectedBrowser = {
  id: "chrome",
  name: "Google Chrome",
  profiles: [profile("Default", "Google Chrome")],
};

describe("DetectedRows", () => {
  it("shows one tappable row per profile, naming the profile only when there are several", () => {
    const onRead = vi.fn();
    const rows = buttons(
      expand(
        createElement(DetectedRows, {
          browsers: [dia, chrome],
          busy: false,
          reading: null,
          onRead,
        }),
      ),
    );
    expect(rows).toHaveLength(3);
    expect(rows.map(text)).toEqual(["DDiaPerson 1", "DDiaWork", "GGoogle Chrome"]);

    click(rows[1]);
    expect(onRead).toHaveBeenCalledWith(dia, dia.profiles[1]);
  });

  it("says which browser is being read and locks the rows while busy", () => {
    const rows = buttons(
      expand(
        createElement(DetectedRows, {
          browsers: [chrome],
          busy: true,
          reading: "Google Chrome",
          onRead: vi.fn(),
        }),
      ),
    );
    expect(rows[0].props.disabled).toBe(true);
    expect(text(rows[0])).toContain("import.readingFrom:Google Chrome");
  });
});

const choices: FolderChoice[] = [
  { id: "dia", name: "Dia", hint: "~/Library/Application Support/Dia/User Data" },
  { id: "arc", name: "Arc", hint: "~/Library/Application Support/Arc/User Data" },
];

describe("FolderRows", () => {
  const render = (copied: string | null, reading: string | null = null) => {
    const onPick = vi.fn();
    const onCopy = vi.fn();
    const props = { choices, busy: false, reading, copied, onPick, onCopy };
    return { onPick, onCopy, props, rows: buttons(expand(createElement(FolderRows, props))) };
  };

  it("picks the folder on the row and copies the path on the chip, not both", () => {
    const { rows, onPick, onCopy } = render(null);
    expect(rows).toHaveLength(4);

    click(rows[0]);
    expect(onPick).toHaveBeenCalledExactlyOnceWith(choices[0]);
    expect(onCopy).not.toHaveBeenCalled();

    click(rows[3]);
    expect(onCopy).toHaveBeenCalledExactlyOnceWith(choices[1]);
    expect(onPick).toHaveBeenCalledTimes(1);
  });

  it("shows each folder path and flips only the copied chip", () => {
    const html = renderToStaticMarkup(createElement(FolderRows, render("arc").props));
    expect(html).toContain("~/Library/Application Support/Dia/User Data");
    expect(html.match(/import\.copied/g)).toHaveLength(1);
    expect(html.match(/import\.copyPath/g)).toHaveLength(1);
    expect(html.indexOf("import.copyPath")).toBeLessThan(html.indexOf("import.copied"));
  });

  it("replaces the path with a progress line while that browser is read", () => {
    const { rows } = render(null, "Dia");
    expect(text(rows[0])).toContain("import.readingFrom:Dia");
    expect(text(rows[0])).not.toContain("User Data");
    expect(text(rows[2])).toContain("Arc/User Data");
  });
});
