// The short "What is this?" explanations behind each (i) button, shared by
// a page's top bar and its card on Home. Our own text, so it may hold <b>.

export type PageInfoText = { title: string; html: string[] };

export const PAGE_INFO: Record<string, PageInfoText> = {
  script: {
    title: "About the Script",
    html: [
      "Your screenplay, written here or imported from Final Draft, Fountain, PDF, or Word.",
      "The app marks props, cast, wardrobe, and more as <b>suggestions</b>. Press <b>Review</b> to accept or reject each one; accepted tags fill every other page.",
    ],
  },
  breakdown: {
    title: "What is a breakdown sheet?",
    html: [
      "One page per scene listing everything it needs, color-coded by department.",
      "It fills in from the tags you accept in the script.",
    ],
  },
  departments: {
    title: "What are department lists?",
    html: [
      "Everything one department needs (props, wardrobe, makeup, and so on), with the scenes each item is in.",
      "They update as you accept tags in the script.",
    ],
  },
  stripboard: {
    title: "What is a stripboard?",
    html: [
      "Your shooting schedule. Each strip is one scene, colored by inside or outside and day or night.",
      "Drag strips onto <b>shoot days</b> (the days you film), in the order you'll film them.",
    ],
  },
  shot_list: {
    title: "What is a shot list?",
    html: [
      "Every camera setup you plan to film, scene by scene.",
      "<b>Size</b> is how much of the frame the subject fills, <b>angle</b> is where the camera looks from, and <b>movement</b> is how it moves. Pick a suggestion or type your own.",
    ],
  },
  storyboards: {
    title: "What are storyboards?",
    html: [
      "A picture for each shot on your shot list, so the whole crew sees the same frame before you film.",
      "Draw a frame here, or add a picture: a sketch, a photo of the location, or a phone snap of a drawing on paper. Stick figures are fine.",
    ],
  },
  equipment: {
    title: "About the Equipment List",
    html: ["Everything each department brings or rents. Pickup and return are rental dates."],
  },
  call_sheets: {
    title: "What is a call sheet?",
    html: [
      "It tells everyone where to be and when, for one shoot day.",
      "Scenes, cast, and locations fill in from your stripboard and contacts. You add the times.",
    ],
  },
  people: {
    title: "About Cast, Crew, and Locations",
    html: [
      "<b>Cast:</b> characters from your script and the actors playing them. The cast number is how call sheets refer to each character; the biggest part is 1.",
      "<b>Crew:</b> everyone working behind the camera. <b>Locations:</b> each set from your script and the real place you'll film it.",
    ],
  },
  day_out_of_days: {
    title: "What is a day out of days?",
    html: [
      "Which shoot days each actor is needed, worked out from the stripboard. Use it to book actors and count paid days.",
      "Click an empty or hold day to mark travel, a hold, or a drop (releasing someone between work days instead of paying them to wait).",
    ],
  },
  exhibit_g: {
    title: "What is an actor time sheet?",
    html: [
      "Union shoots (SAG-AFTRA's Exhibit G) need a record of each actor's day: when they came in, their meal breaks, and when they were let go. Each actor signs it.",
      "Who works and their call come from the call sheet; start, work, and finish come from the day out of days. Type the actual times as the day goes. Late meals are counted as meal penalties.",
    ],
  },
  overheads: {
    title: "What is an overhead?",
    html: [
      "A plan of the set seen from above, showing where the camera, lights, grip gear, and sound go for a shot. Crews use it to set up fast and know what to bring.",
      "Start one from a shot's 3D blocking (its people, props, and camera come along) or from an empty floor. Each piece of gear gets a number for the key, and can be linked to the equipment list.",
    ],
  },
  daily_report: {
    title: "What is a production report?",
    html: [
      "The record of what really happened on a shoot day: what got shot, actual times, and any delays.",
      "Fill it in at wrap. It starts from that day's call sheet.",
    ],
  },
};
