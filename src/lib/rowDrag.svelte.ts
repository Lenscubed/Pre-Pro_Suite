// Drag rows of a table into a new order by their grip handle, or move them
// with the arrow keys while the handle has focus. Spread `row(i)` on each
// row and `handle(i)` on its grip button.

export function moved<T>(list: T[], from: number, to: number): T[] {
  const out = [...list];
  const [x] = out.splice(from, 1);
  out.splice(to, 0, x);
  return out;
}

export class RowDrag {
  armed = $state<number | null>(null);
  from = $state<number | null>(null);
  over = $state<number | null>(null);
  #commit: (from: number, to: number) => void;
  #count: () => number;

  constructor(count: () => number, commit: (from: number, to: number) => void) {
    this.#count = count;
    this.#commit = commit;
  }

  row(i: number) {
    return {
      draggable: this.armed === i,
      class: this.over === i && this.from !== null && this.from !== i ? (this.from < i ? "drop-after" : "drop-before") : this.from === i ? "dragging" : "",
      ondragstart: (e: DragEvent) => {
        this.from = i;
        e.dataTransfer?.setData("text/plain", String(i));
        if (e.dataTransfer) e.dataTransfer.effectAllowed = "move";
      },
      ondragover: (e: DragEvent) => {
        if (this.from === null) return;
        e.preventDefault();
        this.over = i;
      },
      ondrop: (e: DragEvent) => {
        e.preventDefault();
        const from = this.from;
        this.reset();
        if (from !== null && from !== i) this.#commit(from, i);
      },
      ondragend: () => this.reset(),
    };
  }

  handle(i: number) {
    return {
      onpointerdown: () => (this.armed = i),
      onpointerup: () => this.from === null && (this.armed = null),
      onkeydown: (e: KeyboardEvent) => {
        const to = e.key === "ArrowUp" ? i - 1 : e.key === "ArrowDown" ? i + 1 : -1;
        if (to < 0 || to >= this.#count()) return;
        e.preventDefault();
        this.#commit(i, to);
      },
    };
  }

  reset() {
    this.armed = this.from = this.over = null;
  }
}
