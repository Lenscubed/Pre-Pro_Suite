// The equipment list, by department. All text comes from data.json.
#let data = json("/data.json")

#set document(title: data.production + " · Equipment list")
#set page(
  paper: data.paper,
  flipped: true,
  margin: (x: 0.5in, y: 0.5in),
  footer: context [
    #set text(8pt, fill: luma(110))
    #data.production · Equipment list #h(1fr) Page #counter(page).display() of #counter(page).final().first()
  ],
)
#set text(font: "Atkinson Hyperlegible", size: 9pt, fill: luma(20))
#let head(..cols) = cols.pos().map(h => text(7pt, weight: "bold", tracking: 0.05em, upper(h)))

#grid(
  columns: (1fr, auto),
  align: (left + bottom, right + bottom),
  text(16pt, weight: "bold", tracking: 0.06em)[EQUIPMENT LIST],
  text(10pt, fill: luma(90), data.production),
)
#v(-4pt)
#line(length: 100%, stroke: 1.6pt)

#if data.groups.len() == 0 [#text(fill: luma(120))[No equipment yet.]]

#for g in data.groups {
  block(above: 12pt, breakable: true)[
    #grid(columns: (1fr, auto), text(11pt, weight: "bold", g.department), if data.costs { text(10pt, weight: "bold")[Total #g.total] })
    #if data.costs {
      table(
        columns: (2fr, 0.45in, 1.3fr, 0.85in, 0.85in, 0.9in, 0.45in, 0.85in, 1.4fr),
        stroke: 0.4pt + luma(200),
        inset: 4.5pt,
        table.header(..head("Item", "Qty", "Vendor", "Pickup", "Return", "Rate", "Days", "Total", "Notes")),
        ..g.items.map(i => (text(weight: "bold", i.name), i.quantity, i.vendor, i.pickup, i.return_date, i.rate, i.days, text(weight: "bold", i.total), i.notes)).flatten(),
      )
    } else {
      table(
        columns: (2fr, 0.5in, 1.4fr, 0.9in, 0.9in, 0.7in, 1.6fr),
        stroke: 0.4pt + luma(200),
        inset: 4.5pt,
        table.header(..head("Item", "Qty", "Vendor", "Pickup", "Return", "Cost", "Notes")),
        ..g.items.map(i => (text(weight: "bold", i.name), i.quantity, i.vendor, i.pickup, i.return_date, i.cost, i.notes)).flatten(),
      )
    }
  ]
}

#if data.costs and data.groups.len() > 0 [
  #v(8pt)
  #align(right, text(12pt, weight: "bold")[Equipment total #data.total])
]
