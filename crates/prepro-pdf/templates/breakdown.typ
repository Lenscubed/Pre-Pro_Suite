// Breakdown sheets: one page per scene, a colored box per category.
// All text comes from data.json, never from this file.
#let data = json("/data.json")

#set document(title: data.production + " · Breakdown sheets")
#set page(
  paper: data.paper,
  margin: (x: 0.6in, y: 0.55in),
  footer: context [
    #set text(8pt, fill: luma(110))
    #data.production · #data.script #h(1fr) Page #counter(page).display() of #counter(page).final().first()
  ],
)
#set text(font: "Atkinson Hyperlegible", size: 10pt, fill: luma(20))

#let label-text(body) = text(7.5pt, weight: "bold", tracking: 0.06em, fill: luma(90), upper(body))

#let cell(label, value, big: false) = block(inset: (x: 7pt, y: 6pt), width: 100%)[
  #label-text(label) \
  #if big { text(17pt, weight: "bold", fill: rgb("#6e56cf"), value) } else { text(11pt, weight: "bold", value) }
]

#let category(g) = {
  let c = rgb(g.color)
  block(width: 100%, stroke: 1.1pt + c, radius: 4pt, clip: true, breakable: false)[
    #block(width: 100%, fill: c.lighten(82%), inset: (x: 7pt, y: 4pt), below: 0pt)[
      #text(7.5pt, weight: "bold", tracking: 0.05em, upper(g.label))
    ]
    #grid(
      columns: (0pt, 1fr),
      box(height: 0.85in),
      block(inset: (x: 7pt, y: 6pt), width: 100%)[
        #if g.items.len() == 0 [#text(fill: luma(170))[—]] else [
          #for item in g.items [#item \ ]
        ]
      ],
    )
  ]
}

#for (i, s) in data.scenes.enumerate() {
  if i > 0 { pagebreak() }
  grid(
    columns: (1fr, auto),
    align: (left + bottom, right + bottom),
    text(16pt, weight: "bold", tracking: 0.06em)[BREAKDOWN SHEET],
    [#text(10pt, fill: luma(90), data.production) \ #text(9pt, weight: "bold")[Sheet #s.sheet of #data.count]],
  )
  v(-4pt)
  line(length: 100%, stroke: 1.6pt)
  v(2pt)
  block(stroke: 0.6pt + luma(200), radius: 4pt, clip: true, width: 100%)[
    #grid(
      columns: (0.9in, 1.1in, 1fr, 1.2in, 0.9in),
      stroke: (x, y) => if x > 0 { (left: 0.6pt + luma(200)) },
      cell("Scene", s.number, big: true),
      cell("Int / Ext", s.int_ext),
      cell("Set", s.set),
      cell("Day / Night", s.time),
      cell("Pages", s.pages),
    )
  ]
  v(4pt)
  text(font: "Courier Prime", weight: "bold", s.heading)
  if s.synopsis != "" {
    v(2pt)
    block(width: 100%, inset: (x: 7pt, y: 5pt), fill: luma(245), radius: 3pt)[#label-text("Synopsis") \ #s.synopsis]
  }
  v(6pt)
  grid(columns: (1fr, 1fr, 1fr), gutter: 8pt, ..s.groups.map(category))
  if s.speaking.len() > 0 {
    v(6pt)
    text(9pt, fill: luma(90))[Speaking in this scene: #s.speaking.join(", ")]
  }
}

#if data.scenes.len() == 0 [
  #text(14pt)[No scenes yet. Import or write a script first.]
]
