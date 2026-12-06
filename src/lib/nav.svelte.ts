// Where the back button on a page goes: Home, or the page that linked here
// (Call sheets → Edit addresses → back to Call sheets).

export const back = $state({ label: "Home" });

/** The production a saved-version copy was opened from, to go back to it. */
export const cameFrom = $state<{ path: string; title: string; version: string } | { path: ""; title: ""; version: "" }>({ path: "", title: "", version: "" });

/** The Ctrl+K quick jump pop-up. */
export const jump = $state({ open: false });
