// The script as printed pages: Courier 12, ten characters to the inch, 54
// lines a page, every line placed where the app's page layout put it, so
// page numbers match the app exactly. All text comes from data.json.
#let data = json("/data.json")

#set document(title: data.title)
#set page(paper: data.paper, margin: 0in)
#set text(font: "Courier Prime", size: 12pt, fill: luma(10))

#let lm = 1.5in
#let tm = 1in
#let lh = 12pt
#let cw = 7.2pt

#for (pi, p) in data.pages.enumerate() {
  if pi > 0 { pagebreak() }
  // Page number top right, as scripts do, and a small note top left.
  place(top + right, dx: -1in, dy: 0.5in, text(12pt)[#p.number.])
  if data.note != "" or p.header != "" {
    place(top + left, dx: lm, dy: 0.5in, text(8pt, font: "Atkinson Hyperlegible", fill: luma(90))[#data.note#if data.note != "" and p.header != "" [ · ]#p.header])
  }
  for l in p.lines {
    let y = tm + l.row * lh
    if l.hl {
      place(top + left, dx: lm + l.x * cw - 2pt, dy: y - 1.5pt, rect(width: l.w * cw + 4pt, height: lh, fill: rgb("#ffe866"), stroke: none))
    }
    if l.num != "" {
      let nc = if l.gray { luma(165) } else { luma(10) }
      place(top + left, dx: 0.85in, dy: y, text(fill: nc, l.num))
      place(top + left, dx: 7.6in, dy: y, text(fill: nc, l.num))
    }
    place(top + left, dx: lm + l.x * cw, dy: y, text(fill: if l.gray { luma(165) } else { luma(10) }, weight: if l.bold { "bold" } else { "regular" }, l.t))
    if l.star { place(top + left, dx: 7.95in, dy: y, text("*")) }
  }
  // Sides: a cross over the parts of the page that aren't shot today.
  for c in p.cross {
    let y0 = tm + c.at(0) * lh - 2pt
    let y1 = tm + (c.at(1) + 1) * lh - 2pt
    place(top + left, line(start: (lm - 0.1in, y0), end: (7.6in, y1), stroke: 1pt + luma(120)))
    place(top + left, line(start: (lm - 0.1in, y1), end: (7.6in, y0), stroke: 1pt + luma(120)))
  }
  // Lined script: one line per shot down the part of the page it films:
  // straight where the speaker is on camera, wavy where they're off, a
  // crossbar where the shot ends, and an arrow where it carries on.
  let ink = rgb("#c2185b")
  for s in p.shots {
    let x = s.x * 1in
    let y0 = tm + s.from * lh - 3pt
    let y1 = tm + (s.to + 1) * lh - 3pt
    for g in s.segs {
      let a = tm + g.from * lh - 3pt
      let b = tm + (g.to + 1) * lh - 3pt
      if g.wavy {
        let n = calc.max(1, int((b - a) / 4pt))
        let step = (b - a) / n
        for i in range(n) {
          let d = if calc.rem(i, 2) == 0 { 2.5pt } else { -2.5pt }
          place(top + left, line(start: (x - d, a + i * step), end: (x + d, a + (i + 1) * step), stroke: 1.2pt + ink))
        }
      } else {
        place(top + left, line(start: (x, a), end: (x, b), stroke: 1.2pt + ink))
      }
    }
    place(top + left, dx: x - 0.2in, dy: y0 - 10pt, box(width: 0.4in, align(center, text(7pt, font: "Atkinson Hyperlegible", weight: "bold", fill: if s.label { ink } else { luma(150) }, s.shot))))
    if s.more {
      place(top + left, line(start: (x - 3pt, y1 - 4pt), end: (x, y1), stroke: 1.2pt + ink))
      place(top + left, line(start: (x + 3pt, y1 - 4pt), end: (x, y1), stroke: 1.2pt + ink))
    } else {
      place(top + left, line(start: (x - 4pt, y1), end: (x + 4pt, y1), stroke: 1.6pt + ink))
    }
  }
}
