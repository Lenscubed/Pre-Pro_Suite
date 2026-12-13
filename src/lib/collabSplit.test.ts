// Two people in the same line: one presses Enter in the middle while the
// other keeps typing at the end. The typist's words must stay on their own
// (second) half of the line. (y-prosemirror is patched for this: see
// patches/y-prosemirror@1.3.7.patch.)
import { describe, expect, it } from "vitest";
import * as Y from "yjs";
import { updateYFragment } from "y-prosemirror";
import { schema } from "./screenplay";

const meta = () => ({ mapping: new Map(), isOMark: new Map() });
const doc = (...lines: string[]) => schema.node("doc", null, lines.map((l) => schema.node("action", null, l ? schema.text(l) : [])));
const lines = (d: Y.Doc) => d.getXmlFragment("script").toArray().map((e) => (e as Y.XmlElement).toArray().map((t) => (t as Y.XmlText).toString()).join(""));

describe("splitting a line someone else is typing in", () => {
  it("keeps their words on the half they were typing in", () => {
    const a = new Y.Doc();
    const b = new Y.Doc();
    const ma = meta();
    updateYFragment(a, a.getXmlFragment("script"), doc("Hello there world"), ma);
    Y.applyUpdate(b, Y.encodeStateAsUpdate(a));
    // B types at the end of the line...
    const bText = (b.getXmlFragment("script").get(0) as Y.XmlElement).get(0) as Y.XmlText;
    bText.insert(bText.length, " again");
    // ...while A, who hasn't seen it yet, presses Enter after "Hello there".
    updateYFragment(a, a.getXmlFragment("script"), doc("Hello there", " world"), ma);
    Y.applyUpdate(a, Y.encodeStateAsUpdate(b));
    Y.applyUpdate(b, Y.encodeStateAsUpdate(a));
    expect(lines(a)).toEqual(["Hello there", " world again"]);
    expect(lines(b)).toEqual(lines(a));
  });
});
