// Overheads: one top-down plan per page with its numbered gear key.
// The drawing is the SVG the app made from what people placed.
#let data = json("/data.json")

#set document(title: data.production + " · Overheads")
#set page(
  paper: data.paper,
  flipped: true,
  margin: (x: 0.5in, y: 0.5in),
  footer: context [
    #set text(8pt, fill: luma(110))
    #data.production · Overheads #h(1fr) Page #counter(page).display() of #counter(page).final().first()
  ],
)
#set text(font: "Atkinson Hyperlegible", size: 9pt, fill: luma(20))

#let header = [
  #grid(
    columns: (1fr, auto),
    align: (left + bottom, right + bottom),
    text(16pt, weight: "bold", tracking: 0.06em)[OVERHEADS],
    text(10pt, fill: luma(90), data.production),
  )
  #v(-4pt)
  #line(length: 100%, stroke: 1.6pt)
]

#let key(gear) = {
  if gear.len() == 0 {
    text(fill: luma(110))[No gear placed yet.]
  } else {
    table(
      columns: (auto, 1fr, auto),
      stroke: (x, y) => if y == 0 { (bottom: 0.8pt + luma(60)) } else { (bottom: 0.4pt + luma(200)) },
      inset: (x: 4pt, y: 4pt),
      table.header(text(weight: "bold")[\#], text(weight: "bold")[Item], text(weight: "bold")[Dept.]),
      ..gear.map(g => (
        text(weight: "bold", str(g.number)),
        [#g.label #if g.equipment != "" [\ #text(8pt, fill: luma(90))[List: #g.equipment]]],
        text(8pt, g.department),
      )).flatten(),
    )
  }
}

#if data.pages.len() == 0 [
  #header
  #text(fill: luma(110))[No overheads yet. Make one from a scene on the Overheads page.]
]

#for (i, p) in data.pages.enumerate() {
  if i > 0 { pagebreak() }
  header
  block(above: 10pt, below: 6pt, fill: rgb(p.color), inset: (x: 8pt, y: 5pt), radius: 3pt, width: 100%, stroke: 0.4pt + luma(190))[
    #text(weight: "bold")[Scene #p.number] #h(6pt) #p.heading
    #if p.shot != "" [#h(1fr) Shot #p.shot]
  ]
  if p.title != "" { text(12pt, weight: "bold", p.title) }
  grid(
    columns: (1fr, 2.4in),
    column-gutter: 14pt,
    block(width: 100%, height: 5.2in, stroke: 0.8pt + luma(120), radius: 2pt, clip: true, inset: 4pt)[
      #if p.path != "" { align(center + horizon, image(p.path, width: 100%, height: 100%, fit: "contain")) }
    ],
    key(p.gear),
  )
}
