/** Svelte action for small pop-out menus: after it opens, nudges the menu
 *  back inside the window if it would run past an edge. */
export function onScreen(node: HTMLElement) {
  const fit = () => {
    node.style.translate = "";
    const r = node.getBoundingClientRect();
    const pad = 8;
    let dx = 0;
    let dy = 0;
    if (r.right > innerWidth - pad) dx = innerWidth - pad - r.right;
    if (r.left + dx < pad) dx = pad - r.left;
    if (r.bottom > innerHeight - pad) dy = innerHeight - pad - r.bottom;
    if (r.top + dy < pad) dy = pad - r.top;
    if (dx || dy) node.style.translate = `${dx}px ${dy}px`;
  };
  requestAnimationFrame(fit);
  addEventListener("resize", fit);
  return { destroy: () => removeEventListener("resize", fit) };
}
