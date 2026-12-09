// Storyboards: each scene's shots as picture panels, three across.
// All text and pictures come from data.json and the frames people made.
#let data = json("/data.json")

#set document(title: data.production + " · Storyboards")
#set page(
  paper: data.paper,
  flipped: true,
  margin: (x: 0.5in, y: 0.5in),
  footer: context [
    #set text(8pt, fill: luma(110))
    #data.production · Storyboards #h(1fr) Page #counter(page).display() of #counter(page).final().first()
  ],
)
#set text(font: "Atkinson Hyperlegible", size: 9pt, fill: luma(20))

#let panel(p) = block(breakable: false, width: 100%)[
  // The outline hugs the picture, whatever its shape (16:9 sketches,
  // 2.39:1 camera frames). An empty panel is 16:9.
  #if p.path != "" {
    block(width: 100%, stroke: 0.8pt + luma(120), radius: 2pt, clip: true, inset: 0pt, image(p.path, width: 100%))
  } else {
    layout(size => block(width: 100%, height: size.width * 9 / 16, stroke: 0.8pt + luma(120), radius: 2pt, inset: 0pt))
  }
  #v(-6pt)
  #text(weight: "bold", p.number) #if p.how != "" [#h(4pt) #text(fill: luma(90), p.how)]
  #if p.text != "" [\ #text(8.5pt, p.text)]
]

#grid(
  columns: (1fr, auto),
  align: (left + bottom, right + bottom),
  text(16pt, weight: "bold", tracking: 0.06em)[STORYBOARDS],
  text(10pt, fill: luma(90), data.production),
)
#v(-4pt)
#line(length: 100%, stroke: 1.6pt)

#if data.scenes.len() == 0 [
  #text(fill: luma(110))[No shots yet. Plan shots on the shot list, then add frames to them.]
]

#for s in data.scenes {
  block(above: 12pt, below: 6pt, fill: rgb(s.color), inset: (x: 8pt, y: 5pt), radius: 3pt, width: 100%, stroke: 0.4pt + luma(190))[
    #text(weight: "bold")[Scene #s.number] #h(6pt) #s.heading
  ]
  grid(columns: (1fr, 1fr, 1fr), column-gutter: 14pt, row-gutter: 12pt, ..s.panels.map(panel))
}
