// Day out of days: which shoot days each cast member works. Long schedules
// are split into blocks of days; totals print with the last block.
#let data = json("/data.json")

#set document(title: data.production + " · Day out of days")
#set page(
  paper: data.paper,
  flipped: true,
  margin: (x: 0.45in, y: 0.5in),
  footer: context [
    #set text(8pt, fill: luma(110))
    #data.production · Day out of days #h(1fr) SW start work · W work · WF work finish · SWF one day · H hold · T travel · D drop · PW pick up work #h(1fr) Page #counter(page).display() of #counter(page).final().first()
  ],
)
#set text(font: "Atkinson Hyperlegible", size: 8.5pt, fill: luma(20))
#let head(h) = text(7pt, weight: "bold", tracking: 0.04em, upper(h))
#let shade(code) = if code in ("SW", "W", "WF", "SWF", "PW", "PWF") { luma(225) } else if code == "T" { rgb("#dbe9f7") } else if code in ("H", "D") { rgb("#fbeed0") } else { none }

#grid(
  columns: (1fr, auto),
  align: (left + bottom, right + bottom),
  text(16pt, weight: "bold", tracking: 0.06em)[DAY OUT OF DAYS],
  text(10pt, fill: luma(90), data.production),
)
#v(-4pt)
#line(length: 100%, stroke: 1.6pt)

#if data.rows.len() == 0 or data.blocks.len() == 0 [
  #text(fill: luma(120))[No cast is scheduled yet. Put scenes on shoot days in the stripboard first.]
]

#for (bi, b) in data.blocks.enumerate() {
  let last = bi == data.blocks.len() - 1
  let totals = if last { ("Work", "Hold", "Travel", "Total", "Start", "Finish") } else { () }
  block(above: 12pt, breakable: true)[
    #table(
      columns: (0.3in, 1.3in, 1.1in) + b.days.map(_ => 0.42in) + totals.map(t => if t in ("Start", "Finish") { 0.7in } else { 0.42in }),
      stroke: 0.4pt + luma(190),
      inset: (x: 3pt, y: 4pt),
      align: (x, y) => if x < 3 { left + horizon } else { center + horizon },
      table.header(
        head("#"), head("Character"), head("Actor"),
        ..b.days.map(d => [#text(7pt, weight: "bold")[Day #d.number] \ #text(6.5pt, fill: luma(100), d.date)]),
        ..totals.map(head),
      ),
      ..data.rows.map(r => {
        let cells = r.cells.slice(b.start, b.start + b.days.len())
        (
          r.number, text(weight: "bold", r.character), r.actor,
          ..cells.map(c => table.cell(fill: shade(c), text(weight: "bold", c))),
          ..if last { (str(r.work), str(r.hold), str(r.travel), text(weight: "bold", str(r.total)), r.start, r.finish) } else { () },
        )
      }).flatten(),
    )
  ]
}
