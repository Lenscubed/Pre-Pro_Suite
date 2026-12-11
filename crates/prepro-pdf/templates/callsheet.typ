// A call sheet: where everyone needs to be, and when, for one shoot day.
// All text comes from data.json, never from this file.
#let data = json("/data.json")
#let t = data.times

#set document(title: data.production + " · Call sheet · " + data.day_label)
#set page(
  paper: data.paper,
  margin: (x: 0.5in, y: 0.5in),
  footer: context [
    #set text(7.5pt, fill: luma(110))
    #data.production · #data.day_label #h(1fr) Page #counter(page).display() of #counter(page).final().first()
  ],
)
#set text(font: "Atkinson Hyperlegible", size: 9pt, fill: luma(20))

#let date-label(d) = if d == "" { "Date not set" } else {
  let p = d.split("-").map(int)
  datetime(year: p.at(0), month: p.at(1), day: p.at(2)).display("[weekday], [month repr:long] [day padding:none], [year]")
}
#let or-dash(v) = if v == "" { text(fill: luma(160))[—] } else { v }
#let label(s) = text(7pt, weight: "bold", tracking: 0.06em, fill: luma(90), upper(s))
#let box-cell(l, v, big: false) = block(inset: 6pt, width: 100%)[
  #label(l) \
  #if big { text(15pt, weight: "bold", or-dash(v)) } else { text(10pt, weight: "bold", or-dash(v)) }
]
#let section(title) = block(above: 10pt, below: 4pt, text(10pt, weight: "bold", tracking: 0.04em, upper(title)))
#let head(..cols) = cols.pos().map(h => text(7pt, weight: "bold", tracking: 0.05em, upper(h)))

// Header: production, day, date and the main call time.
#grid(
  columns: (1fr, auto),
  align: (left + bottom, right + bottom),
  [#text(16pt, weight: "bold", tracking: 0.06em)[CALL SHEET] \ #text(10pt, fill: luma(80), data.production)#if data.info.company != "" [ · #data.info.company]],
  [#text(12pt, weight: "bold")[#data.day_label] \ #date-label(data.date)],
)
#v(-2pt)
#line(length: 100%, stroke: 1.6pt)
#let office = (data.info.address, data.info.phone, data.info.email).filter(v => v != "")
#if office.len() > 0 [
  #v(-2pt)
  #text(8pt)[#text(weight: "bold")[Production office:] #office.join(" · ")]
]

#block(stroke: 0.6pt + luma(200), radius: 4pt, clip: true, width: 100%)[
  #grid(
    columns: (1.3fr, 1fr, 1fr, 1fr, 1fr),
    stroke: (x, y) => if x > 0 { (left: 0.6pt + luma(200)) },
    box-cell("Crew call", t.crew_call, big: true),
    box-cell("Shooting call", t.shoot_call),
    box-cell("Lunch", t.lunch),
    box-cell("Est. wrap", t.wrap),
    box-cell("Pages", data.pages),
  )
]
#v(4pt)
#grid(
  columns: (2fr, 1fr, 1fr),
  gutter: 6pt,
  [#label("Weather") \ #or-dash(t.weather)],
  [#label("Sunrise") \ #or-dash(t.sunrise)],
  [#label("Sunset") \ #or-dash(t.sunset)],
)
#if data.key_contacts.len() > 0 [
  #v(4pt)
  #block(stroke: 0.6pt + luma(200), radius: 4pt, inset: 6pt, width: 100%)[
    #label("Key contacts") \
    #data.key_contacts.map(k => [#text(weight: "bold", k.role): #k.name#if k.phone != "" [ #h(2pt) #k.phone]]).join(h(14pt))
  ]
]
#if t.notes != "" [
  #block(above: 8pt, fill: rgb("#fff8db"), inset: 7pt, radius: 3pt, width: 100%)[#label("Notes") \ #t.notes]
]

#section("Locations")
#if data.locations.len() == 0 [#text(fill: luma(140))[No scenes scheduled on this day yet.]] else {
  table(
    columns: (1fr, 1.6fr, 1.2fr, 1.4fr),
    stroke: 0.4pt + luma(200),
    inset: 5pt,
    table.header(..head("Set", "Address", "Parking", "Nearest hospital")),
    ..data.locations.map(l => (
      text(weight: "bold", l.set),
      [#or-dash(l.address) #if l.contact != "" [\ #l.contact #l.phone]],
      or-dash(l.parking),
      or-dash(l.hospital),
    )).flatten(),
  )
}

#section("Scenes")
#if data.scenes.len() == 0 [#text(fill: luma(140))[None yet.]] else {
  let timed = data.timed
  let cols = (0.5in, 0.5in, 2fr, 1.6fr, 0.55in)
  table(
    columns: if timed { (0.7in, ..cols) } else { cols },
    stroke: 0.4pt + luma(190),
    inset: 4.5pt,
    table.header(..if timed { head("Start", "Scene", "I/E", "Set", "Cast", "Pages") } else { head("Scene", "I/E", "Set", "Cast", "Pages") }),
    ..data.scenes.map(s => {
      let c = rgb(s.color)
      let banner(b) = if timed {
        (table.cell(fill: luma(240), text(8pt, b.time)), table.cell(colspan: 5, fill: luma(240), text(weight: "bold", b.text)))
      } else {
        (table.cell(colspan: 5, fill: luma(240), text(weight: "bold", b.text)),)
      }
      let lunch = if s.lunch != none {
        (table.cell(fill: luma(240), text(8pt, s.lunch)), table.cell(colspan: 5, fill: luma(240), text(weight: "bold")[Lunch]))
      } else { () }
      let before = s.banners.map(banner).flatten()
      let row = (
        table.cell(fill: c, text(weight: "bold", s.number)),
        table.cell(fill: c, s.int_ext),
        table.cell(fill: c)[#s.set #if s.time != "" [— #s.time] #if s.synopsis != "" [\ #text(8pt, style: "italic", s.synopsis)]],
        table.cell(fill: c, s.cast),
        table.cell(fill: c, align(right, s.pages)),
      )
      let start = [#s.start #if s.minutes != "" [\ #text(7pt, fill: luma(90), s.minutes)]]
      if timed { lunch + before + (table.cell(fill: c, text(8pt, start)),) + row } else { before + row }
    }).flatten(),
    ..data.banners_after.map(b => if timed {
      (table.cell(fill: luma(240), text(8pt, b.time)), table.cell(colspan: 5, fill: luma(240), text(weight: "bold", b.text)))
    } else {
      (table.cell(colspan: 5, fill: luma(240), text(weight: "bold", b.text)),)
    }).flatten(),
  )
}

#section("Cast")
#if data.cast.len() == 0 [#text(fill: luma(140))[No cast in today's scenes.]] else {
  table(
    columns: (0.35in, 1.2fr, 1.2fr, 0.9fr, 0.7fr, 0.7fr, 0.7fr, 0.7fr),
    stroke: 0.4pt + luma(200),
    inset: 4.5pt,
    table.header(..head("#", "Character", "Actor", "Phone", "Scenes", "Pickup", "Makeup", "On set")),
    ..data.cast.map(c => (
      text(weight: "bold", c.number), text(weight: "bold", c.character), or-dash(c.actor), or-dash(c.phone),
      c.scenes, or-dash(c.pickup), or-dash(c.makeup), or-dash(c.on_set),
    )).flatten(),
  )
}

#if data.needs.len() > 0 {
  section("What departments need today")
  grid(
    columns: (1fr, 1fr, 1fr),
    gutter: 6pt,
    ..data.needs.map(n => block(stroke: (left: 3pt + rgb(n.color)), inset: (left: 6pt, y: 3pt), width: 100%)[
      #label(n.label) \ #n.items.join(", ")
    ]),
  )
}

#section("Crew")
#if data.crew.len() == 0 [#text(fill: luma(140))[Add your crew on the People page.]] else {
  table(
    columns: (1.1fr, 1.4fr, 1.2fr, 1fr, 0.8fr),
    stroke: 0.4pt + luma(200),
    inset: 4.5pt,
    table.header(..head("Department", "Role", "Name", "Phone", "Call")),
    ..data.crew.map(c => (c.department, c.role, text(weight: "bold", c.name), or-dash(c.phone), or-dash(c.call))).flatten(),
  )
}
