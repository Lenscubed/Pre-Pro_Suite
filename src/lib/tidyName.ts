/**
 * The tidy catalog name for words tagged in a script, so the script's
 * capitalization (CAPS for emphasis, first-mention cast names) doesn't carry
 * into breakdowns and lists. Mirrors `tidy_name` in prepro-core catalog.rs.
 */
export function tidyName(category: string, raw: string): string {
  const cast = category === "cast";
  return raw
    .trim()
    .split(/\s+/)
    .map((word, i) => {
      const letters = [...word].filter((c) => /\p{L}/u.test(c));
      const upper = letters.every((c) => c === c.toUpperCase());
      const lower = letters.every((c) => c === c.toLowerCase());
      if (!upper && !lower) return word;
      let start = cast || i === 0;
      let run = 0;
      let prev = "";
      let out = "";
      for (const c of word) {
        if (/\p{L}/u.test(c)) {
          out += start ? c.toUpperCase() : c.toLowerCase();
          start = false;
          run++;
        } else {
          out += c;
          if (cast && (c === "-" || (c === "'" && run === 1 && /\p{L}/u.test(prev)))) {
            start = true;
            run = 0;
          }
        }
        prev = c;
      }
      return out;
    })
    .join(" ");
}
