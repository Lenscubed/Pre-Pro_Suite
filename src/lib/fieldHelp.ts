// Hover help for column headings and fields: what each one means and who on
// a crew usually fills it in, in plain English for first-time crews.
// FieldHelp.svelte shows it for any table heading with one of these names,
// or for any element with a data-help attribute.

export const FIELD_HELP: Record<string, string> = {
  Character: "The part in the script. Filled in from the script.",
  Actor: "Who plays the part. The producer or casting person fills this in.",
  Scenes: "Scenes this appears in. Filled in from the script.",
  Phone: "Best number on shoot days. Shown on call sheets and the contact sheet.",
  Email: "For sending call sheets and alerts. Kept private to the production.",
  Role: "Their job on set, such as Gaffer or Script supervisor. Sets what they can edit when shared.",
  Department: "The team they're part of, such as Camera, Sound, or Art.",
  Set: "Where a scene takes place in the story, from the scene heading.",
  Address: "The real place you film. The location manager or producer fills this in.",
  Contact: "Who to call at the location, usually the owner or manager.",
  Parking: "Where cast and crew park, so nobody blocks a driveway.",
  "Nearest hospital": "Required on most call sheets for safety. Usually added by the location manager or 1st AD.",
  Permit: "Your filming permit: its number, status, or who issued it.",
  "Getting there": "Directions or landmarks for finding the place.",
  "Map link": "A link to the place on a map, opened from phones on set.",
  Minor: "Under 18. Minors can only work limited hours.",
  Item: "The piece of gear or thing to rent or bring.",
  Qty: "How many you need.",
  Vendor: "Where it comes from: a rental house, a store, or someone's garage.",
  Pickup: "When you collect it. Rentals are usually charged from this day.",
  Return: "When it goes back.",
  Cost: "What it costs in total. Optional.",
  Rate: "The rental price per day, per week, or flat.",
  Days: "Days you're charged for: pickup to return, or every shoot day.",
  Size: "How much of the frame the subject fills, from extreme wide to extreme close-up. Usually picked by the director and DP.",
  Angle: "Where the camera looks from: eye level, high, low, or overhead.",
  Movement: "How the camera moves during the shot: static, pan, dolly, handheld, and so on.",
  Lens: "The lens's focal length, such as 35mm. Usually set by the DP.",
  Description: "What we see in the shot, in a few words.",
  Call: "When this person needs to be on set. The 1st AD sets call times.",
  Makeup: "When this actor goes into hair and makeup.",
  "On set": "When this actor needs to be ready on set.",
  Arrived: "When they actually got there. Filled in on the day by the 2nd AD.",
  Wrapped: "When they actually finished. Filled in on the day by the 2nd AD.",
  Work: "Days this actor shoots.",
  Hold: "Days this actor is paid to stay available without shooting.",
  Travel: "Days spent traveling to or from the shoot.",
  Start: "Their first working day.",
  Finish: "Their last working day.",
  "Total pages": "How much of the script, in eighths of a page, the way schedules count length.",
  Planned: "What the schedule expected.",
  Actual: "What really happened on the day.",
};

/** The help for an element: its data-help, or its table heading's name. */
export function helpFor(el: Element): string {
  const own = el.getAttribute("data-help");
  if (own) return own;
  if (el.tagName === "TH") return FIELD_HELP[(el.textContent ?? "").trim()] ?? "";
  return "";
}
