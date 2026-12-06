// The contact sheet: how to reach everyone on the production. Crew by
// department, then cast by cast ID. All text comes from data.json.
#let data = json("/data.json")
#let info = data.info

#set document(title: data.production + " · Contact sheet")
#set page(
  paper: data.paper,
  margin: (x: 0.6in, y: 0.55in),
  footer: context [
    #set text(8pt, fill: luma(110))
    #data.production · Contact sheet · Private: please don't share #h(1fr) Page #counter(page).display() of #counter(page).final().first()
  ],
)
#set text(font: "Atkinson Hyperlegible", size: 9.5pt, fill: luma(20))

#let or-dash(v) = if v == "" { text(fill: luma(160))[—] } else { v }
#let head(..cols) = cols.pos().map(h => text(7.5pt, weight: "bold", tracking: 0.05em, upper(h)))
#let office = (info.address, info.phone, info.email).filter(v => v != "")

#grid(
  columns: (1fr, auto),
  align: (left + bottom, right + bottom),
  [#text(16pt, weight: "bold", tracking: 0.06em)[CONTACT SHEET] \ #text(10pt, fill: luma(80), data.production)],
  [#if info.company != "" [#text(10pt, weight: "bold", info.company)]],
)
#v(-4pt)
#line(length: 100%, stroke: 1.6pt)
#if office.len() > 0 [
  #text(8.5pt)[#text(weight: "bold")[Production office:] #office.join(" · ")]
]

#let people-table(rows) = table(
  columns: (1.4fr, 1.6fr, 1fr, 1.8fr),
  stroke: 0.4pt + luma(200),
  inset: 5pt,
  table.header(..head("Name", "Role", "Phone", "Email")),
  ..rows.map(p => (text(weight: "bold", p.name), or-dash(p.role), or-dash(p.phone), or-dash(p.email))).flatten(),
)

#block(above: 12pt, below: 4pt, text(11pt, weight: "bold")[Crew])
#if data.departments.len() == 0 [
  #text(fill: luma(140))[No crew yet. Add people under Cast, crew, and locations.]
]
#for d in data.departments [
  #block(above: 8pt, below: 3pt, text(8pt, weight: "bold", tracking: 0.06em, fill: luma(80), upper(d.name)))
  #people-table(d.people)
]

#block(above: 14pt, below: 4pt, text(11pt, weight: "bold")[Cast])
#if data.cast.len() == 0 [#text(fill: luma(140))[No cast yet.]] else {
  table(
    columns: (0.45in, 1.3fr, 1.4fr, 1fr, 1.8fr),
    stroke: 0.4pt + luma(200),
    inset: 5pt,
    table.header(..head("ID", "Character", "Actor", "Phone", "Email")),
    ..data.cast.map(c => (
      text(weight: "bold", c.number), c.character, or-dash(c.actor), or-dash(c.phone), or-dash(c.email),
    )).flatten(),
  )
}
