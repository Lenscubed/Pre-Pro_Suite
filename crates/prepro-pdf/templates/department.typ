// A department list: every element of one category with its scenes.
// All text comes from data.json, never from this file.
#let data = json("/data.json")
#let c = rgb(data.color)

#set document(title: data.production + " · " + data.label)
#set page(
  paper: data.paper,
  margin: (x: 0.7in, y: 0.6in),
  footer: context [
    #set text(8pt, fill: luma(110))
    #data.production · #data.label #h(1fr) Page #counter(page).display() of #counter(page).final().first()
  ],
)
#set text(font: "Atkinson Hyperlegible", size: 10.5pt, fill: luma(20))

#text(9pt, weight: "bold", tracking: 0.08em, fill: luma(90), upper(data.production))
#v(-6pt)
#text(22pt, weight: "bold", fill: c.darken(25%), data.label)
#v(2pt)

#if data.items.len() == 0 [
  #text(fill: luma(120))[Nothing in this department yet. Accept tags in the script and they appear here.]
] else {
  table(
    columns: (2fr, 2fr, 1.2fr, 0.9fr),
    stroke: (x, y) => (bottom: 0.5pt + luma(215)),
    inset: (x: 6pt, y: 7pt),
    fill: (x, y) => if y == 0 { c.lighten(85%) },
    table.header(
      ..("Item", "Notes", "Scenes", "Total pages").map(h => text(8pt, weight: "bold", tracking: 0.06em, upper(h))),
    ),
    ..data.items.map(i => (text(weight: "bold", i.name), i.notes, i.scenes, i.pages)).flatten(),
  )
}
