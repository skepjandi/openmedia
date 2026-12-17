(config) => {
  if (window.top !== window || location.origin !== config.origin) return undefined;

  const SENSITIVE =
    /password|passwd|passcode|\bpin\b|card|cvc|cvv|ccv|iban|routing|bank|account.?number|one.?time|\botp\b|verification.?code|captcha|\bssn\b|social.?security|tax.?id|passport|birth|\bdob\b|secret|token/;
  const RULES = [
    [/e-?mail/, "email"],
    [/phone|mobile|telephone|\btel\b/, "phone"],
    [/company|organi[sz]ation|employer|business.?name/, "company"],
    [/first.?name|given.?name|fname|forename/, "firstName"],
    [/last.?name|family.?name|surname|lname/, "lastName"],
    [/address.?(2|line.?2)|apartment|\bapt\b|\bsuite\b|\bunit\b|addr2/, "address2"],
    [/address|street|addr1|address.?(1|line.?1)/, "address1"],
    [/\bcity\b|\btown\b|locality/, "city"],
    [/\bstate\b|province|region|county/, "region"],
    [/postal|post.?code|\bzip\b|postcode/, "postal"],
    [/\bcountry\b/, "country"],
    [/full.?name|\bname\b/, "name"],
  ];
  const AUTOCOMPLETE = {
    "given-name": "firstName",
    "family-name": "lastName",
    name: "name",
    email: "email",
    tel: "phone",
    organization: "company",
    "street-address": "address1",
    "address-line1": "address1",
    "address-line2": "address2",
    "address-level2": "city",
    "address-level1": "region",
    "postal-code": "postal",
    country: "country",
    "country-name": "country",
  };
  const REFUSED_AUTOCOMPLETE = new Set([
    "one-time-code",
    "new-password",
    "current-password",
  ]);


  const classify = (el) => {
    const tokens = (el.getAttribute("autocomplete") || "").toLowerCase().split(/\s+/);
    if (tokens.some((t) => t.startsWith("cc-") || REFUSED_AUTOCOMPLETE.has(t))) return null;
    if (el.type === "email") return "email";
    if (el.type === "tel") return "phone";
    const standard = tokens.find((t) => AUTOCOMPLETE[t]);
    if (standard) return AUTOCOMPLETE[standard];
    const text = [
      el.name,
      el.id,
      el.placeholder,
      el.getAttribute("aria-label"),
      ...Array.from(el.labels || [], (label) => label.textContent),
    ]
      .join(" ")
      .toLowerCase();
    if (SENSITIVE.test(text)) return null;
    const rule = RULES.find(([pattern]) => pattern.test(text));
    if (!rule) return null;
    if (rule[1] === "name" && /user|file|domain|host|nick|product|brand|company/.test(text)) {
      return null;
    }
    return rule[1];
  };

  const eligible = (el) => {
    if (el.disabled || el.readOnly) return false;
    if (el.tagName !== "TEXTAREA" && !["", "text", "email", "tel"].includes(el.type)) {
      return false;
    }
    const box = el.getBoundingClientRect();
    return box.width > 0 && box.height > 0 && getComputedStyle(el).visibility !== "hidden";
  };

  const scopeOf = () => {
    const active = document.activeElement;
    const form = active && active.closest ? active.closest("form") : null;
    return form || document;
  };


  const labelOf = (el) => {
    const text = el.labels?.[0]?.textContent || el.placeholder || el.getAttribute("aria-label") || el.name || "";
    return text.replace(/\s+/g, " ").trim().slice(0, 60);
  };

  const setValue = (el, value) => {
    const proto = el.tagName === "TEXTAREA" ? HTMLTextAreaElement.prototype : HTMLInputElement.prototype;
    Object.getOwnPropertyDescriptor(proto, "value").set.call(el, value);
    el.dispatchEvent(new Event("input", { bubbles: true }));
    el.dispatchEvent(new Event("change", { bubbles: true }));
    el.dispatchEvent(new Event("blur"));
  };

  const fields = Array.from(scopeOf().querySelectorAll("input, textarea"))
    .filter(eligible)
    .map((el) => ({ el, kind: classify(el) }))
    .filter((field) => field.kind)
    .map((field, index) => ({ ...field, index }));
  if (config.mode === "detect") {
    return {
      fields: fields.map(({ el, kind, index }) => ({ index, kind, label: labelOf(el) })),
    };
  }

  const picks = new Map(config.picks.map((pick) => [pick.index, pick]));
  let filled = 0;
  for (const { el, kind, index } of fields) {
    const pick = picks.get(index);
    if (!pick || pick.kind !== kind || el.value !== "") continue;
    setValue(el, pick.value);
    filled += 1;
  }
  return { filled };
}
