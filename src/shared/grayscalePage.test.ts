// @vitest-environment jsdom

import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { evaluate, resetDocument, scriptSource } from "../test-support/injectedScript";

const SOURCE = scriptSource("grayscale/page.js");
const KEY = "__openmediaGrayscale";
const USAGE = "__openmediaGrayscaleUsage";

interface Config {
  enabled: boolean;
  schedule: { kind: "always" | "time" | "system" };
  sites: Record<string, "on" | "off">;
}

type PageScript = (config: Config) => void;

function run(config: Partial<Config>, host = "example.com") {
  const location = { hostname: host };
  const scope = { top: undefined as unknown, location };
  scope.top = scope;
  evaluate<PageScript>(SOURCE, { window: scope, location })({
    enabled: false,
    schedule: { kind: "always" },
    sites: {},
    ...config,
  });
}

const grey = () => document.getElementById("openmedia-grayscale") !== null;

function usage(on: boolean) {
  (document as unknown as Record<string, (on: boolean) => void>)[USAGE](on);
}

function teardown() {
  (document as unknown as Record<string, (() => void) | undefined>)[KEY]?.();
}

beforeEach(() => {
  resetDocument();
});

afterEach(teardown);

describe("grayscale page script and a usage reminder", () => {
  it("stays colour until the page is told its reminder was reached, then back again", () => {
    run({});
    expect(grey()).toBe(false);
    usage(true);
    expect(grey()).toBe(true);
    usage(false);
    expect(grey()).toBe(false);
  });

  it("never overrides the reader's own choice for the site", () => {
    run({ sites: { "example.com": "off" } });
    usage(true);
    expect(grey()).toBe(false);
  });

  it("takes only a true boolean and is gone after teardown", () => {
    run({});
    usage("yes" as unknown as boolean);
    expect(grey()).toBe(false);
    teardown();
    expect(USAGE in document).toBe(false);
  });
});
