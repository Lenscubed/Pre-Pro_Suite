// Actor time sheet, laid out like SAG-AFTRA's Exhibit G performers'
// production time report. All text comes from data.json, never from this file.
#let data = json("/data.json")

#set document(title: data.production + " · Actor time sheet · " + data.day_label)
#set page(
  paper: data.paper,
  flipped: true,
  margin: (x: 0.4in, y: 0.45in),
  footer: context [
    #set text(7pt, fill: luma(110))
    #data.production · Actor time sheet · #data.day_label #h(1fr) Meal penalties follow the basic 6-hour rule; check your union agreement. #h(1fr) Page #counter(page).display() of #counter(page).final().first()
  ],
)
#set text(font: "Atkinson Hyperlegible", size: 8.5pt, fill: luma(20))

#let date-label(d) = if d == "" { "Date not set" } else {
  let q = d.split("-").map(int)
  datetime(year: q.at(0), month: q.at(1), day: q.at(2)).display("[weekday], [month repr:long] [day padding:none], [year]")
}
#let head(..cols) = cols.pos().map(h => align(center + horizon, text(6.5pt, weight: "bold", tracking: 0.04em, upper(h))))

#grid(
  columns: (1fr, auto),
  align: (left + bottom, right + bottom),
  [#text(15pt, weight: "bold", tracking: 0.06em)[PERFORMERS' PRODUCTION TIME REPORT] \ #text(9.5pt, fill: luma(80))[#data.production · Exhibit G style]],
  [#text(12pt, weight: "bold")[#data.day_label] \ #date-label(data.date)],
)
#v(-2pt)
#line(length: 100%, stroke: 1.6pt)
#v(4pt)

#if data.rows.len() == 0 [#text(fill: luma(140))[No cast works on this day.]] else {
  table(
    columns: (0.25in, 1.1fr, 1.1fr, 0.42in, 0.58in, 0.6in, 0.58in, 0.58in, 0.58in, 0.58in, 0.58in, 0.66in, 0.6in, 0.75in, 0.45in, 1.3fr),
    stroke: 0.4pt + luma(170),
    inset: (x: 3pt, y: 9pt),
    align: (col, row) => if col == 1 or col == 2 or col == 15 { left + horizon } else { center + horizon },
    table.header(
      ..head("#", "Character", "Performer", "W S F H", "Called", "Report MU/WD", "On set", "1st meal out", "1st meal in", "2nd meal out", "2nd meal in", "Dismissed on set", "Out MU/WD", "Stunt adj. / Outfits", "Meal pen.", "Performer's signature"),
    ),
    ..data.rows.map(r => (
      if r.number == none { [] } else { str(r.number) },
      text(weight: "bold", r.character),
      r.actor,
      text(weight: "bold", r.status),
      r.called,
      r.makeup_in, r.on_set, r.meal1_out, r.meal1_in, r.meal2_out, r.meal2_in, r.dismissed, r.makeup_out,
      (r.stunt, r.outfits).filter(x => x != "").join(" / "),
      if r.penalties == none { [] } else { text(weight: "bold", fill: if r.penalties > 0 { rgb("#cf222e") } else { luma(20) }, str(r.penalties)) },
      [],
    )).flatten(),
  )
  v(6pt)
  text(9pt)[Meal penalties this day: *#str(data.penalties)*]
}

#v(1fr)
#grid(
  columns: (1fr, 1fr),
  gutter: 24pt,
  [#line(length: 100%, stroke: 0.6pt) #text(7pt, fill: luma(90))[PRODUCTION REPRESENTATIVE]],
  [#line(length: 100%, stroke: 0.6pt) #text(7pt, fill: luma(90))[DATE]],
)
