// Daily production report: what was actually shot on one day.
// All text comes from data.json, never from this file.
#let data = json("/data.json")
#let p = data.planned
#let a = data.actual

#set document(title: data.production + " · Production report · " + data.day_label)
#set page(
  paper: data.paper,
  margin: (x: 0.5in, y: 0.5in),
  footer: context [
    #set text(7.5pt, fill: luma(110))
    #data.production · Production report · #data.day_label #h(1fr) Page #counter(page).display() of #counter(page).final().first()
  ],
)
#set text(font: "Atkinson Hyperlegible", size: 9pt, fill: luma(20))

#let date-label(d) = if d == "" { "Date not set" } else {
  let q = d.split("-").map(int)
  datetime(year: q.at(0), month: q.at(1), day: q.at(2)).display("[weekday], [month repr:long] [day padding:none], [year]")
}
#let or-dash(v) = if v == "" { text(fill: luma(160))[—] } else { v }
#let label(s) = text(7pt, weight: "bold", tracking: 0.06em, fill: luma(90), upper(s))
#let section(title) = block(above: 10pt, below: 4pt, text(10pt, weight: "bold", tracking: 0.04em, upper(title)))
#let head(..cols) = cols.pos().map(h => text(7pt, weight: "bold", tracking: 0.05em, upper(h)))

#grid(
  columns: (1fr, auto),
  align: (left + bottom, right + bottom),
  [#text(16pt, weight: "bold", tracking: 0.06em)[DAILY PRODUCTION REPORT] \ #text(10pt, fill: luma(80), data.production)],
  [#text(12pt, weight: "bold")[#data.day_label] \ #date-label(data.date)],
)
#v(-2pt)
#line(length: 100%, stroke: 1.6pt)

#grid(
  columns: (1fr, 1fr, 1fr),
  gutter: 6pt,
  block(stroke: 0.6pt + luma(200), radius: 4pt, inset: 6pt, width: 100%)[#label("Pages shot") \ #text(15pt, weight: "bold", data.pages_done) of #data.pages_scheduled],
  block(stroke: 0.6pt + luma(200), radius: 4pt, inset: 6pt, width: 100%)[#label("Scenes done") \ #text(15pt, weight: "bold", str(data.scenes_done)) of #data.scenes.len()],
  block(stroke: 0.6pt + luma(200), radius: 4pt, inset: 6pt, width: 100%)[#label("Shots done") \ #text(15pt, weight: "bold", str(data.shots_done)) of #data.shots_total],
)

#section("Times")
#table(
  columns: (1.3fr, 1fr, 1fr),
  stroke: 0.4pt + luma(200),
  inset: 5pt,
  table.header(..head("", "Planned", "Actual")),
  [Crew call], or-dash(p.crew_call), or-dash(a.crew_call),
  [First shot], or-dash(p.shoot_call), or-dash(a.first_shot),
  [Lunch], or-dash(p.lunch), or-dash(if a.lunch_start == "" { "" } else if a.lunch_end == "" { a.lunch_start } else { a.lunch_start + " to " + a.lunch_end }),
  [Camera wrap], [], or-dash(a.camera_wrap),
  [Wrap], or-dash(p.wrap), or-dash(a.wrap),
)

#section("Scenes")
#if data.scenes.len() == 0 [#text(fill: luma(140))[No scenes were scheduled on this day.]] else {
  table(
    columns: (auto, 1fr, auto, auto, auto),
    stroke: 0.4pt + luma(200),
    inset: 5pt,
    table.header(..head("Scene", "Set", "Pages", "Shots", "Status")),
    ..data.scenes.map(s => (
      text(weight: "bold", s.number),
      [#s.int_ext #s.set #if s.time != "" [· #s.time]],
      s.pages,
      if s.shots_total == 0 { or-dash("") } else [#s.shots_done of #s.shots_total],
      text(weight: "bold", fill: if s.status == "Done" { rgb("#1a7f37") } else if s.status == "Not shot" { rgb("#cf222e") } else { luma(20) }, s.status),
    )).flatten(),
  )
}

#if data.cast.len() > 0 {
  section("Cast")
  table(
    columns: (1.2fr, 1.2fr, 1fr, 1fr, 1fr),
    stroke: 0.4pt + luma(200),
    inset: 5pt,
    table.header(..head("Character", "Actor", "Called", "Arrived", "Wrapped")),
    ..data.cast.map(c => (text(weight: "bold", c.character), or-dash(c.actor), or-dash(c.called), or-dash(c.arrived), or-dash(c.wrapped))).flatten(),
  )
}

#for (title, v) in (("Delays", data.delays), ("Accidents and injuries", data.incidents), ("Notes", data.notes)) {
  if v != "" {
    section(title)
    block(width: 100%, v)
  }
}
