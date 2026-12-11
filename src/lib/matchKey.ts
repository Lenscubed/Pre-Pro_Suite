/**
 * How tags are matched: by the script's words, ignoring capitals, an
 * extension like "(V.O.)", a trailing "'s", and extra spaces. "JOHN'S
 * (CONT'D)" and "John" both give "john". Mirrors prepro_core::script::match_key.
 */
export function matchKey(words: string): string {
  return words
    .split("(")[0]
    .trim()
    .replace(/\^$/, "")
    .trim()
    .toLowerCase()
    .replace(/['’]s$/, "")
    .replace(/['’]$/, "")
    .split(/\s+/)
    .filter(Boolean)
    .join(" ");
}
