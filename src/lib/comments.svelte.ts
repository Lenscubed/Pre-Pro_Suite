// Open-comment counts for the little badges, and which thread is open.

import { api } from "./api";

export const thread = $state({
  counts: {} as Record<string, number>,
  open: null as { target: string; title: string } | null,
});

export async function refreshCounts() {
  try {
    thread.counts = await api.commentCounts();
  } catch {
    thread.counts = {};
  }
}

export function openThread(target: string, title: string) {
  thread.open = { target, title };
}
