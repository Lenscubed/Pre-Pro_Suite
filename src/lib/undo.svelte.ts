// Undo for editors that save on close. It watches the editor's state and
// keeps a copy each time it settles (after a drag ends, a field is typed),
// so Ctrl+Z steps back one change at a time. Make it while the component
// starts up: it sets up an effect.
import { untrack } from "svelte";

export class UndoStack {
  #past: string[] = [];
  #last: string;
  #timer: ReturnType<typeof setTimeout> | undefined;
  #pending = "";
  canUndo = $state(false);

  constructor(
    private read: () => unknown,
    private write: (json: string) => void,
    settle = 300,
  ) {
    this.#last = JSON.stringify(untrack(read));
    $effect(() => {
      const now = JSON.stringify(read());
      untrack(() => {
        if (now === this.#last) {
          clearTimeout(this.#timer);
          this.#pending = "";
          return;
        }
        this.#pending = now;
        clearTimeout(this.#timer);
        this.#timer = setTimeout(() => this.#settle(), settle);
      });
    });
  }

  #settle() {
    if (!this.#pending) return;
    this.#past.push(this.#last);
    this.#last = this.#pending;
    this.#pending = "";
    this.canUndo = true;
  }

  undo() {
    clearTimeout(this.#timer);
    this.#settle();
    const before = this.#past.pop();
    if (before === undefined) return;
    this.#last = before;
    this.canUndo = this.#past.length > 0;
    this.write(before);
  }
}
