// The shooting schedule ("one-liner"): each shoot day with one line per
// scene, colored like its strip. All text comes from data.json.
#let data = json("/data.json")

#set document(title: data.production + " · Shooting schedule")
#set page(
  paper: data.paper,
  margin: (x: 0.6in, y: 0.55in),
  footer: context [
    #set text(8pt, fill: luma(110))
    #data.production · Shooting schedule #h(1fr) Page #counter(page).display() of #counter(page).final().first()
  ],
)
#set text(font: "Atkinson Hyperlegible", size: 9.5pt, fill: luma(20))

#let date-label(d) = if d == "" { "Date not set" } else {
  let p = d.split("-").map(int)
  datetime(year: p.at(0), month: p.at(1), day: p.at(2)).display("[weekday], [month repr:long] [day padding:none], [year]")
}

#let strip-rows(strips) = strips.map(s => if s.kind == "banner" {
  (table.cell(colspan: 5, fill: luma(235), align(center, text(weight: "bold", s.text))),)
} else {
  let c = rgb(s.color)
  (
    table.cell(fill: c, text(weight: "bold", s.number)),
    table.cell(fill: c, s.int_ext),
    table.cell(fill: c)[#s.set #if s.time != "" [— #s.time] #if s.synopsis != "" [\ #text(8pt, style: "italic", s.synopsis)]],
    table.cell(fill: c, s.cast),
    table.cell(fill: c, align(right, s.pages)),
  )
}).flatten()

#let strip-table(strips) = table(
  columns: (0.55in, 0.55in, 2.4fr, 2fr, 0.6in),
  stroke: 0.4pt + luma(190),
  inset: (x: 5pt, y: 4.5pt),
  table.header(..("Scene", "I/E", "Set", "Cast", "Pages").map(h => text(7.5pt, weight: "bold", tracking: 0.05em, upper(h)))),
  ..strip-rows(strips),
)

#grid(
  columns: (1fr, auto),
  align: (left + bottom, right + bottom),
  text(16pt, weight: "bold", tracking: 0.06em)[SHOOTING SCHEDULE],
  text(10pt, fill: luma(90), data.production),
)
#v(-4pt)
#line(length: 100%, stroke: 1.6pt)

#if data.days.len() == 0 [
  #text(fill: luma(110))[No shoot days yet. Add days on the stripboard and drag scenes onto them.]
]

#for (i, d) in data.days.enumerate() {
  block(breakable: true, above: 14pt)[
    #block(fill: luma(25), inset: (x: 8pt, y: 6pt), radius: 3pt, width: 100%, below: 4pt)[
      #set text(fill: white)
      #text(weight: "bold")[#d.label] #h(6pt) #date-label(d.date) #h(1fr) #d.pages pages
    ]
    #if d.notes != "" [#text(9pt, style: "italic", d.notes) #v(2pt)]
    #if d.strips.len() == 0 [#text(fill: luma(140))[Nothing scheduled.]] else [#strip-table(d.strips)]
  ]
}

#if data.unscheduled.len() > 0 [
  #v(14pt)
  #text(11pt, weight: "bold")[Not scheduled yet]
  #strip-table(data.unscheduled)
]

#if data.cast_key.len() > 0 [
  #v(14pt)
  #text(11pt, weight: "bold")[Cast IDs]
  #v(2pt)
  #text(8.5pt, fill: luma(90))[The Cast column uses these numbers.]
  #grid(
    columns: (1fr, 1fr, 1fr),
    gutter: 5pt,
    ..data.cast_key.map(c => [#text(weight: "bold", c.number). #c.character#if c.actor != "" [ (#c.actor)]]),
  )
]
