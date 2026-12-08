// Gentle checks for phone numbers and email addresses. They never stop a
// save: crews type things like "ask at front desk", so a field only shows a
// hint when what's typed doesn't look like a number or an address.

export type ContactKind = "phone" | "email";

/** A short hint when `value` doesn't look like a phone number or email, or "" when it's fine (or empty). */
export function contactWarning(kind: ContactKind, value: string): string {
  const v = value.trim();
  if (!v) return "";
  if (kind === "email") {
    return /^[^\s@]+@[^\s@]+\.[^\s@.]{2,}$/.test(v) ? "" : "This doesn't look like an email address, like name@example.com.";
  }
  // Digits with the usual separators, an optional + in front, and an optional extension.
  const [main] = v.split(/\s*(?:ext\.?|x|#)\s*\d+$/i);
  if (/[^\d\s()+.\-/]/.test(main)) return "This doesn't look like a phone number.";
  const digits = main.replace(/\D/g, "").length;
  if (digits < 7) return "This phone number looks too short.";
  if (digits > 15) return "This phone number looks too long.";
  return "";
}
