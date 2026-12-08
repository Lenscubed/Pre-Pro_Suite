// Suggestions under a text field, in the app's own menu style (a <datalist>
// shows the system's menu instead). Typing filters the list; arrow keys and
// Enter pick one; the field stays free text.
//
//   <input use:suggest={["Wide", "Close-up"]} />

export function suggest(input: HTMLInputElement, initial: readonly string[] = []) {
  let options = initial;
  let menu: HTMLUListElement | null = null;
  let shown: string[] = [];
  let active = -1;
  const id = `sug-${Math.random().toString(36).slice(2)}`;
  input.setAttribute("role", "combobox");
  input.setAttribute("aria-autocomplete", "list");
  input.setAttribute("aria-expanded", "false");
  input.setAttribute("autocomplete", "off");

  function matches(): string[] {
    const q = input.value.trim().toLowerCase();
    const all = options.filter((o) => o.toLowerCase() !== q);
    if (!q) return all;
    const starts = all.filter((o) => o.toLowerCase().startsWith(q));
    const within = all.filter((o) => !o.toLowerCase().startsWith(q) && o.toLowerCase().includes(q));
    return [...starts, ...within];
  }

  function close() {
    menu?.remove();
    menu = null;
    active = -1;
    input.setAttribute("aria-expanded", "false");
    input.removeAttribute("aria-activedescendant");
  }

  function pick(v: string) {
    input.value = v;
    input.dispatchEvent(new Event("input", { bubbles: true }));
    input.dispatchEvent(new Event("change", { bubbles: true }));
    close();
  }

  function render() {
    shown = matches();
    if (!shown.length || document.activeElement !== input) return close();
    if (!menu) {
      menu = document.createElement("ul");
      menu.className = "select-menu suggest-menu";
      menu.id = id;
      menu.setAttribute("role", "listbox");
      menu.addEventListener("pointerdown", (e) => e.preventDefault());
      document.body.append(menu);
      input.setAttribute("aria-controls", id);
      input.setAttribute("aria-expanded", "true");
    }
    active = Math.min(active, shown.length - 1);
    menu.replaceChildren(
      ...shown.map((o, i) => {
        const li = document.createElement("li");
        li.id = `${id}-${i}`;
        li.setAttribute("role", "option");
        li.textContent = o;
        if (i === active) li.classList.add("active");
        li.addEventListener("pointermove", () => {
          if (active === i) return;
          active = i;
          mark();
        });
        li.addEventListener("click", () => pick(o));
        return li;
      }),
    );
    place();
  }

  function mark() {
    if (!menu) return;
    [...menu.children].forEach((li, i) => li.classList.toggle("active", i === active));
    if (active >= 0) {
      input.setAttribute("aria-activedescendant", `${id}-${active}`);
      menu.children[active]?.scrollIntoView({ block: "nearest" });
    } else input.removeAttribute("aria-activedescendant");
  }

  function place() {
    if (!menu) return;
    const r = input.getBoundingClientRect();
    const below = innerHeight - r.bottom - 8;
    const above = r.top - 8;
    const up = below < 180 && above > below;
    menu.classList.toggle("up", up);
    Object.assign(menu.style, {
      left: `${r.left}px`,
      top: `${up ? r.top - 4 : r.bottom + 4}px`,
      minWidth: `${Math.max(r.width, 140)}px`,
      maxHeight: `${Math.min(280, up ? above : below)}px`,
    });
  }

  function onkey(e: KeyboardEvent) {
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      if (!menu) {
        active = -1;
        render();
      }
      if (!menu) return;
      e.preventDefault();
      const n = shown.length;
      active = e.key === "ArrowDown" ? (active + 1) % n : (active - 1 + n) % n;
      mark();
    } else if (e.key === "Enter" && menu && active >= 0) {
      e.preventDefault();
      e.stopPropagation();
      pick(shown[active]);
    } else if (e.key === "Escape" && menu) {
      e.preventDefault();
      e.stopPropagation();
      close();
    }
  }

  const onfocus = () => render();
  const oninput = () => {
    active = -1;
    render();
  };
  input.addEventListener("focus", onfocus);
  input.addEventListener("click", onfocus);
  input.addEventListener("input", oninput);
  input.addEventListener("keydown", onkey);
  input.addEventListener("blur", close);
  addEventListener("scroll", place, true);

  return {
    update(next: readonly string[] = []) {
      options = next;
      if (menu) render();
    },
    destroy() {
      close();
      input.removeEventListener("focus", onfocus);
      input.removeEventListener("click", onfocus);
      input.removeEventListener("input", oninput);
      input.removeEventListener("keydown", onkey);
      input.removeEventListener("blur", close);
      removeEventListener("scroll", place, true);
    },
  };
}
