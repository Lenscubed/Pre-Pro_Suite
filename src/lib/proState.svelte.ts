// The open production's pro tools, for components deep in the tree (such
// as the PDF button) that don't get the project summary passed down.
import type { ProTools } from "./types";

export const proState = $state<{ pro: ProTools | null }>({ pro: null });
