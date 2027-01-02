const ALLOWED: Record<string, true> = {
  b: true,
  blockquote: true,
  br: true,
  caption: true,
  code: true,
  dd: true,
  div: true,
  dl: true,
  dt: true,
  em: true,
  figcaption: true,
  figure: true,
  h1: true,
  h2: true,
  h3: true,
  h4: true,
  h5: true,
  h6: true,
  hr: true,
  i: true,
  li: true,
  ol: true,
  p: true,
  pre: true,
  q: true,
  s: true,
  small: true,
  span: true,
  strong: true,
  sub: true,
  sup: true,
  table: true,
  tbody: true,
  td: true,
  tfoot: true,
  th: true,
  thead: true,
  tr: true,
  u: true,
  ul: true,
};

const DROP: Record<string, true> = {
  aside: true,
  base: true,
  audio: true,
  button: true,
  canvas: true,
  embed: true,
  form: true,
  iframe: true,
  img: true,
  footer: true,
  input: true,
  link: true,
  math: true,
  meta: true,
  noscript: true,
  nav: true,
  object: true,
  script: true,
  option: true,
  picture: true,
  select: true,
  style: true,
  svg: true,
  template: true,
  textarea: true,
  source: true,
  track: true,
  video: true,
};

/** The web address a page's link leads to, or `null` for one the app does not open. */
function linkTarget(href: string | null, address: string): string | null {
  const value = href?.trim();
  if (!value || value.startsWith("#")) return null;
  try {
    const url = new URL(value, address);
    return url.protocol === "http:" || url.protocol === "https:" ? url.href : null;
  } catch {
    return null;
  }
}

/** The address of the rebuilt link an event happened on. */
export function linkAt(target: EventTarget): string | null {
  return target instanceof Element
    ? (target.closest<HTMLElement>("a[data-href]")?.dataset.href ?? null)
    : null;
}

/**
 * Rebuilds page markup from inert text and a strict tag allowlist; no page attributes survive.
 * A link keeps only its web address, resolved against the article's, and not as `href`: the shell
 * is privileged, so no click, drag or menu may navigate it. A link without one becomes plain text.
 */
export function sanitizeArticleHtml(html: string, address: string): string {
  const source = new DOMParser().parseFromString(html.slice(0, 100_000), "text/html");
  const clean = document.createElement("div");

  const copy = (node: Node, parent: Element) => {
    if (node.nodeType === Node.TEXT_NODE) {
      parent.append(document.createTextNode(node.textContent ?? ""));
      return;
    }
    if (!(node instanceof Element)) return;
    const tag = node.tagName.toLowerCase();
    if (node.hasAttribute("hidden") || node.getAttribute("aria-hidden")?.toLowerCase() === "true")
      return;
    if (DROP[tag] === true) return;
    const target = tag === "a" ? linkTarget(node.getAttribute("href"), address) : null;
    if (target) {
      const link = document.createElement("a");
      link.dataset.href = target;
      link.setAttribute("role", "link");
      link.tabIndex = 0;
      node.childNodes.forEach((child) => copy(child, link));
      parent.append(link);
      return;
    }
    if (ALLOWED[tag] !== true) {
      node.childNodes.forEach((child) => copy(child, parent));
      return;
    }
    const element = document.createElement(tag);
    node.childNodes.forEach((child) => copy(child, element));
    parent.append(element);
  };

  source.body.childNodes.forEach((node) => copy(node, clean));
  return clean.innerHTML;
}
