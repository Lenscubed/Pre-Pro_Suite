import { beforeEach, describe, expect, it } from "vitest";
import { mock } from "./mock";

describe("browser mock mirrors the core's rules", () => {
  beforeEach(() => {
    mock.close_project();
    mock.create_project({ path: "/tmp/Short", title: " Short " });
  });

  it("creates a project with the full palette", () => {
    const s = mock.project_summary();
    expect(s.title).toBe("Short");
    expect(s.categories).toHaveLength(13);
    expect(s.documents[0].kind).toBe("catalog");
  });

  it("adds, counts, searches and removes elements", () => {
    const gun = mock.add_element({ category: "props", name: "Revolver", notes: "" });
    mock.add_element({ category: "props", name: "lantern", notes: "" });
    expect(mock.project_summary().categories.find((c) => c.category.id === "props")?.count).toBe(2);
    expect(mock.list_elements().map((e) => e.name)).toEqual(["lantern", "Revolver"]);
    expect(mock.search_elements({ text: "REV" })).toHaveLength(1);
    mock.remove_element({ id: gun.id });
    expect(mock.project_summary().element_total).toBe(1);
  });

  it("rejects blank names and unknown categories", () => {
    expect(() => mock.add_element({ category: "props", name: "  ", notes: "" })).toThrow();
    expect(() => mock.add_element({ category: "dialogue", name: "x", notes: "" })).toThrow();
  });

  it("keeps comments like the core: mentions, resolving, counts", () => {
    mock.add_crew({ patch: { name: "Ana Ruiz" } });
    const list = mock.add_comment({ comment: { target: "scene:abc", author: "Jo", text: "  @ana ruiz warmer light?  " } });
    expect(list[0].text).toBe("@ana ruiz warmer light?");
    expect(list[0].mentions).toEqual(["Ana Ruiz"]);
    mock.add_comment({ comment: { target: "day:1", author: " ", text: "Rain plan?" } });
    expect(mock.comments({}).find((c) => c.target === "day:1")?.author).toBe("Someone");
    expect(mock.comment_counts()["scene:abc"]).toBe(1);
    mock.resolve_comment({ id: list[0].id, resolved: true });
    expect(mock.comment_counts()["scene:abc"]).toBeUndefined();
    expect(() => mock.add_comment({ comment: { target: "nonsense", author: "Jo", text: "x" } })).toThrow();
    expect(() => mock.add_comment({ comment: { target: "scene:abc", author: "Jo", text: "  " } })).toThrow();
    const reply = mock.add_comment({ comment: { target: "", author: "Ana", text: "Yes", parent: list[0].id } });
    const r = reply.find((c) => c.author === "Ana");
    expect(r?.parent).toBe(list[0].id);
    expect(r?.target).toBe("scene:abc");
    mock.remove_comment({ id: list[0].id });
    expect(mock.comments({ target: "scene:abc" })).toHaveLength(0);
  });

  it("keeps schedule versions and swaps them", () => {
    mock.close_project();
    mock.create_project({ path: "/tmp/V", title: "V" });
    mock.import_script({ source: "EXT. PARK - DAY\n\nSun.\n\nINT. GYM - DAY\n\nShelter.\n", fileName: "s.fountain" });
    mock.add_shoot_day({ date: "2027-01-04" });
    mock.add_shoot_day({ date: "2027-01-05" });
    let b = mock.board();
    const [s1, s2] = b.unscheduled.map((s) => s.sid);
    mock.move_strip({ sid: s1, day: b.days[0].id, index: 0 });
    mock.move_strip({ sid: s2, day: b.days[1].id, index: 0 });
    expect(() => mock.save_schedule_version({ name: " " })).toThrow();
    const rain = mock.save_schedule_version({ name: "Rain plan" }).versions[0];
    expect([rain.days, rain.scenes]).toEqual([2, 2]);
    mock.move_strip({ sid: s2, day: b.days[0].id, index: 0 });
    const c = mock.compare_schedule_version({ id: rain.id });
    expect(c.changes.map((x) => [x.current_day, x.other_day])).toEqual([[1, 2]]);
    b = mock.switch_schedule_version({ id: rain.id });
    expect(b.days[1].strips).toHaveLength(1);
    const v = mock.schedule_versions();
    expect([v.current, v.versions[0].name, v.versions[0].id]).toEqual(["Rain plan", "Main schedule", rain.id]);
    mock.delete_schedule_version({ id: rain.id });
    expect(mock.schedule_versions().versions).toHaveLength(0);
  });

  it("publishes call sheets and tracks opens", () => {
    mock.close_project();
    mock.create_project({ path: "/tmp/P", title: "P" });
    mock.import_script({ source: "INT. BUS - NIGHT\n\nHi.\n", fileName: "s.fountain" });
    const day = mock.add_shoot_day({ date: "2027-01-04" }).days[0].id;
    mock.add_crew({ patch: { name: "Ana" } });
    mock.add_crew({ patch: { name: "Ben" } });
    let p = mock.publish_call_sheet({ day, by: "Jo" });
    expect([p.versions[0].version, p.changed, p.not_opened]).toEqual([1, false, ["Ana", "Ben"]]);
    expect(mock.record_call_sheet_opened({ day, version: 1, name: "ana" })).toBe(true);
    expect(mock.record_call_sheet_opened({ day, version: 1, name: "Ana" })).toBe(false);
    expect(mock.call_sheet_publishing({ day }).not_opened).toEqual(["Ben"]);
    mock.update_call_times({ day, patch: { crew_call: "7am" } });
    expect(mock.call_sheet_publishing({ day }).changed).toBe(true);
    p = mock.publish_call_sheet({ day, by: "Jo" });
    expect([p.versions[0].version, p.changed, p.not_opened.length]).toEqual([2, false, 2]);
  });

  it("numbers second unit days on their own", () => {
    mock.close_project();
    mock.create_project({ path: "/tmp/U", title: "U" });
    for (let i = 0; i < 3; i++) mock.add_shoot_day({ date: "" });
    const id = mock.board().days[1].id;
    const b = mock.update_shoot_day({ id, patch: { second_unit: true } });
    expect(b.days.map((d) => [d.second_unit, d.number])).toEqual([[false, 1], [true, 1], [false, 2]]);
    const sheet = mock.call_sheet({ day: id });
    expect([sheet.day_number, sheet.day_count, sheet.second_unit]).toEqual([1, 1, true]);
    expect(mock.day_out_of_days().days.map((d) => d.label)).toEqual(["Day 1", "2nd unit day 1", "Day 2"]);
  });

  it("keeps a daily report", () => {
    mock.close_project();
    mock.create_project({ path: "/tmp/R", title: "R" });
    mock.import_script({ source: "INT. BUS - NIGHT\n\nMARA\nHi.\n", fileName: "s.fountain" });
    // On the cast list: only cast reaches the stripboard.
    const mara = mock.add_element({ category: "cast", name: "Mara", notes: "" });
    const day = mock.add_shoot_day({ date: "2027-01-04" }).days[0].id;
    const sid = mock.board().unscheduled[0].sid;
    mock.move_strip({ sid, day, index: 0 });
    let r = mock.set_report_scene({ day, sid, status: "done" });
    expect([r.scenes[0].status, r.eighths_done]).toEqual(["done", r.scenes[0].scene.eighths]);
    r = mock.update_daily_report({ day, patch: { first_shot: " 8:40 AM ", delays: "Rain" } });
    expect([r.actual.first_shot, r.delays]).toEqual(["8:40 AM", "Rain"]);
    r = mock.set_report_cast({ day, element: mara.id, character: "Mara", arrived: "7am", wrapped: null });
    expect(r.cast[0].arrived).toBe("7am");
    expect(mock.set_report_scene({ day, sid, status: "unknown" }).scenes[0].status).toBe("unknown");
  });
});

describe("saved versions", () => {
  it("saves, renames and deletes", () => {
    mock.create_project({ path: "/demo/V", title: "V" });
    expect(() => mock.save_version({ name: " ", by: "" })).toThrow();
    const v = mock.save_version({ name: "Table read", by: "Ana" });
    expect(mock.list_versions().map((x) => x.name)).toEqual(["Table read"]);
    mock.rename_version({ id: v.id, name: "Locked" });
    expect(mock.list_versions()[0].name).toBe("Locked");
    mock.delete_version({ id: v.id });
    expect(mock.list_versions()).toEqual([]);
  });
});

describe("production details", () => {
  it("keeps details, key contacts, synopses and cast IDs", () => {
    mock.close_project();
    mock.create_project({ path: "/tmp/P", title: "P" });
    mock.import_script({ source: "INT. BUS - NIGHT\n\nMARA\nHi.\n", fileName: "s.fountain" });
    expect(mock.update_production_info({ patch: { company: " Lantern " } }).company).toBe("Lantern");
    mock.add_crew({ patch: { name: "Sam", role: "Director", department: "Direction" } });
    mock.add_crew({ patch: { name: "Ola", role: "Gaffer", department: "Lighting" } });
    const sid = mock.board().unscheduled[0].sid;
    mock.add_element({ category: "cast", name: "MARA", notes: "" });
    expect(mock.board().unscheduled[0].cast_ids).toEqual([1]);
    mock.set_synopsis({ sid, text: " Mara  boards. " });
    expect(mock.board().unscheduled[0].synopsis).toBe("Mara boards.");
    expect(() => mock.set_synopsis({ sid, text: "x".repeat(161) })).toThrow();
    const day = mock.add_shoot_day({ date: "2027-01-04" }).days[0].id;
    mock.move_strip({ sid, day, index: 0 });
    const sheet = mock.call_sheet({ day });
    expect(sheet.key_contacts.map((k) => k.name)).toEqual(["Sam"]);
    expect(sheet.info.company).toBe("Lantern");
  });
});

describe("storyboards", () => {
  it("adds, orders, captions and removes frames", () => {
    mock.close_project();
    mock.create_project({ path: "/tmp/S", title: "S" });
    mock.import_script({ source: "INT. BUS - NIGHT\n\nMara waits.\n", fileName: "s.fountain" });
    const sid = mock.board().unscheduled[0].sid;
    const shot = mock.add_shot({ sid, patch: {} }).flatMap((s) => s.shots)[0].id;
    const png = btoa("\x89PNG\r\n\x1a\nxxxx");
    expect(() => mock.add_frame({ shot: "nope", data: png, drawn: false })).toThrow();
    expect(() => mock.add_frame({ shot, data: btoa("text"), drawn: false })).toThrow();
    const a = mock.add_frame({ shot, data: png, drawn: true })[0].id;
    const b = mock.add_frame({ shot, data: btoa("\xFF\xD8\xFFjpg"), drawn: false })[1].id;
    expect(mock.move_frame({ id: b, index: 0 }).map((f) => f.id)).toEqual([b, a]);
    expect(mock.set_frame_caption({ id: a, caption: " Turns. " })[1].caption).toBe("Turns.");
    expect(mock.remove_frame({ id: b }).map((f) => f.id)).toEqual([a]);
    expect(mock.storyboard_frames()[0].drawn).toBe(true);
  });
});

describe("sample production", () => {
  it("fills the script, schedule, call sheets, and shots like the core", () => {
    mock.open_sample({ days: ["2027-01-04", "2027-01-05", "2027-01-06", "2027-01-07"] });
    const b = mock.board();
    expect(b.unscheduled).toEqual([]);
    expect(b.days.map((d) => d.strips.length)).toEqual([2, 2, 2, 2]);
    expect(mock.cast_list().map((c) => c.element.name).slice(0, 2)).toEqual(["Macbeth", "Lady Macbeth"]);
    expect(mock.department({ category: "props" }).map((i) => i.element.name)).toContain("Letter");
    expect(mock.call_sheet({ day: b.days[0].id }).times.crew_call).toBe("6:00 AM");
    expect(mock.shot_list()[0].shots.length).toBe(3);
  });
});

describe("overheads", () => {
  it("belong to scenes, check links, and keep plans", () => {
    mock.create_project({ path: "/tmp/oh", title: "Oh" });
    mock.import_script({ source: "INT. KITCHEN - NIGHT\n\nMara waits.\n\nEXT. YARD - NIGHT\n\nRain.\n", fileName: "s.fountain" });
    const [kitchen, yard] = mock.board().unscheduled.map((s) => s.sid);
    const shot = mock.add_shot({ sid: kitchen, patch: {} })[0].shots[0].id;
    expect(() => mock.add_overhead({ sid: "nope", patch: {} })).toThrow();
    expect(() => mock.add_overhead({ sid: yard, patch: { shot } })).toThrow();
    const y = mock.add_overhead({ sid: yard, patch: {} });
    const k = mock.add_overhead({ sid: kitchen, patch: { title: " Wide ", shot, plan: '{"v":1,"gear":[]}', picture: "<svg></svg>" } });
    expect(k.title).toBe("Wide");
    expect(mock.overheads({}).map((o) => o.id)).toEqual([k.id, y.id]);
    expect(() => mock.update_overhead({ id: k.id, patch: { plan: "[1]" } })).toThrow();
    expect(() => mock.update_overhead({ id: k.id, patch: { picture: "<script>" } })).toThrow();
    expect(mock.update_overhead({ id: k.id, patch: { shot: "" } }).shot).toBeNull();
    mock.remove_overhead({ id: k.id });
    expect(mock.overheads({ sid: kitchen })).toEqual([]);
  });
});

describe("Ctrl+Z (mock, like app_undo)", () => {
  it("steps list changes back and forward, and skips paused ones", () => {
    mock.create_project({ path: "/tmp/Z", title: "Z" });
    expect(mock.undo().done).toBe(false);
    const [ana] = mock.add_crew({ patch: { name: "Ana", role: "Gaffer", department: "Grip and electric", phone: "", email: "" } } as never);
    mock.update_crew({ id: ana.id, patch: { role: "Key grip" } } as never);
    mock.remove_crew({ id: ana.id });
    expect(mock.crew()).toHaveLength(0);
    expect(mock.undo()).toMatchObject({ done: true, can_redo: true });
    expect(mock.crew()[0]).toMatchObject({ id: ana.id, role: "Key grip" });
    mock.undo();
    expect(mock.crew()[0].role).toBe("Gaffer");
    mock.redo();
    expect(mock.crew()[0].role).toBe("Key grip");
    mock.set_undo_paused({ paused: true });
    mock.add_crew({ patch: { name: "Bo", role: "", department: "", phone: "", email: "" } } as never);
    mock.set_undo_paused({ paused: false });
    mock.undo();
    expect(mock.crew().map((c) => c.name).sort()).toEqual(["Ana", "Bo"]);
    expect(mock.crew().find((c) => c.name === "Ana")?.role).toBe("Gaffer");
  });
});
