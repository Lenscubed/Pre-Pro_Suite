// The shot list, scene by scene. All text comes from data.json.
#let data = json("/data.json")

#set document(title: data.production + " · Shot list")
#set page(
  paper: data.paper,
  flipped: true,
  margin: (x: 0.5in, y: 0.5in),
  footer: context [
    #set text(8pt, fill: luma(110))
    #data.production · Shot list #h(1fr) Page #counter(page).display() of #counter(page).final().first()
  ],
)
#set text(font: "Atkinson Hyperlegible", size: 9pt, fill: luma(20))
// A tick box: filled once the shot is filmed (the bundled fonts have no check mark).
#let tick(done) = box(width: 7pt, height: 7pt, stroke: 0.7pt + luma(90), radius: 1pt, fill: if done { luma(40) } else { none })
#let head(..cols) = cols.pos().map(h => text(7pt, weight: "bold", tracking: 0.05em, upper(h)))

#grid(
  columns: (1fr, auto),
  align: (left + bottom, right + bottom),
  text(16pt, weight: "bold", tracking: 0.06em)[SHOT LIST],
  text(10pt, fill: luma(90), data.production),
)
#v(-4pt)
#line(length: 100%, stroke: 1.6pt)

#if data.scenes.len() == 0 [#text(fill: luma(120))[No shots planned yet.]]

#for s in data.scenes {
  block(above: 12pt, breakable: true)[
    #block(fill: rgb(s.color), stroke: 0.5pt + luma(170), inset: (x: 7pt, y: 5pt), radius: 3pt, width: 100%, below: 3pt)[
      #text(font: "Courier Prime", weight: "bold", s.heading) #h(1fr) Scene #s.number
    ]
    #table(
      columns: (0.4in, 0.5in, 0.9in, 0.9in, 0.9in, 0.6in, 3fr, 1.6fr),
      stroke: 0.4pt + luma(200),
      inset: 4.5pt,
      table.header(..head("Done", "Shot", "Size", "Angle", "Movement", "Lens", "Description", "Notes")),
      ..s.shots.map(x => (
        align(center, tick(x.done)),
        text(weight: "bold", x.number), x.size, x.angle, x.movement, x.lens,
        [#x.description #if x.vfx [\ #text(7.5pt, weight: "bold", fill: rgb("#00829f"))[VFX] #if x.plate != "" [#text(7.5pt)[Plate: #x.plate]]]],
        x.notes,
      )).flatten(),
    )
  ]
}
