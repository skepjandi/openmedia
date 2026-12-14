declare module "jsdom" {
  export class JSDOM {
    constructor(
      markup?: string,
      options?: {
        pretendToBeVisual?: boolean;
        runScripts?: "outside-only";
        url?: string;
      },
    );
    readonly window: Window & typeof globalThis;
  }
}
