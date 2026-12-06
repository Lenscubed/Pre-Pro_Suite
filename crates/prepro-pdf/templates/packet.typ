// Location packets: one section per location, with the team's photos.
// All text comes from data.json, never from this file.
#let data = json("/data.json")

#set document(title: data.production + " · Location packet")
#set page(
  paper: data.paper,
  margin: (x: 0.6in, y: 0.6in),
  footer: context [
    #set text(7.5pt, fill: luma(110))
    #data.production · Location packet #h(1fr) Page #counter(page).display() of #counter(page).final().first()
  ],
)
#set text(font: "Atkinson Hyperlegible", size: 9.5pt, fill: luma(20))

#let or-dash(v) = if v == "" { text(fill: luma(160))[—] } else { v }
#let label(s) = text(7pt, weight: "bold", tracking: 0.06em, fill: luma(90), upper(s))
#let field(l, v) = block(below: 8pt)[#label(l) \ #or-dash(v)]

#if data.locations.len() == 0 [
  #text(fill: luma(140))[No locations yet. They come from the scene headings of your script.]
]

#for (i, p) in data.locations.enumerate() {
  let l = p.location
  if i > 0 { pagebreak() }
  grid(
    columns: (1fr, auto),
    align: (left + bottom, right + bottom),
    [#text(8pt, weight: "bold", tracking: 0.08em, fill: luma(90))[LOCATION PACKET] \ #text(18pt, weight: "bold", l.set)],
    text(9pt, fill: luma(80), data.production),
  )
  v(-2pt)
  line(length: 100%, stroke: 1.4pt)
  grid(
    columns: (1fr, 1fr),
    gutter: 14pt,
    [
      #field("Address", l.address)
      #field("Contact", if l.contact == "" and l.phone == "" { "" } else { l.contact + " " + l.phone })
      #field("Parking", l.parking)
      #field("Nearest hospital", l.hospital)
    ],
    [
      #field("Permit", l.permit)
      #field("Getting there", l.directions)
      #field("Map", if l.map_link == "" { "" } else { link(l.map_link, l.map_link) })
      #field("Scenes", l.scenes.join(", "))
      #field("Shoot days", p.days.map(d => d.label + if d.date != "" { " (" + d.date + ")" } else { "" }).join(", "))
    ],
  )
  if l.notes != "" {
    block(above: 4pt, fill: rgb("#fff8db"), inset: 7pt, radius: 3pt, width: 100%)[#label("Notes") \ #l.notes]
  }
  if p.photos.len() > 0 {
    block(above: 12pt, below: 6pt, text(10pt, weight: "bold", tracking: 0.04em)[PHOTOS])
    grid(
      columns: (1fr, 1fr),
      gutter: 10pt,
      ..p.photos.map(ph => block(breakable: false)[
        #image(ph.path, width: 100%, height: 2.4in, fit: "contain")
        #if ph.caption != "" { text(8.5pt, fill: luma(70), ph.caption) }
      ]),
    )
  }
}
