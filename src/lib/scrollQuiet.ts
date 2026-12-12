// While the page is scrolling, hover effects pause (html.scrolling), so cards
// don't flicker as they slide under a still pointer.

export function quietWhileScrolling(): () => void {
  let timer: ReturnType<typeof setTimeout> | undefined;
  const root = document.documentElement;
  const onScroll = () => {
    if (!timer) root.classList.add("scrolling");
    clearTimeout(timer);
    timer = setTimeout(() => {
      timer = undefined;
      root.classList.remove("scrolling");
    }, 150);
  };
  window.addEventListener("scroll", onScroll, { passive: true, capture: true });
  return () => {
    window.removeEventListener("scroll", onScroll, { capture: true });
    clearTimeout(timer);
    root.classList.remove("scrolling");
  };
}
