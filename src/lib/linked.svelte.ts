// The linked panel: one scene and everything tied to it (cast, props, shots,
// storyboard frames, and its shoot day), open beside any page.

export const linked = $state({
  /** The scene shown in the panel, or null when it's closed. */
  sid: null as string | null,
  /** A scene to scroll to and flash once the next page has drawn it. */
  focus: null as string | null,
});

export function showLinked(sid: string) {
  linked.sid = sid;
}

/** Scrolls to the scene marked data-scene on the page and flashes it, waiting up to two seconds for it to load. */
export function focusScene(sid: string) {
  const until = performance.now() + 2000;
  const look = () => {
    const el = document.querySelector<HTMLElement>(`main [data-scene="${CSS.escape(sid)}"], [data-scene="${CSS.escape(sid)}"]`);
    if (el) {
      el.scrollIntoView({ block: "center", behavior: "smooth" });
      el.classList.remove("flash");
      void el.offsetWidth;
      el.classList.add("flash");
      setTimeout(() => el.classList.remove("flash"), 1600);
    } else if (performance.now() < until) {
      requestAnimationFrame(look);
    }
  };
  requestAnimationFrame(look);
}
