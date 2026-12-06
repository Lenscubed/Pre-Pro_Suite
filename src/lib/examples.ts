// One everyday example per breakdown category, for people new to the terms.
// They come from the app's sample scenes, never from a production's script.

export const CATEGORY_EXAMPLES: Record<string, string> = {
  cast: "MARA",
  stunts: "Mara's fall down the stairs",
  extras_silent: "Waitress who hands Mara a note",
  extras_atmosphere: "Diner customers",
  special_effects: "Rain on the windows",
  visual_effects: "Neon sign replaced in post",
  props: "Old revolver",
  vehicles_animals: "Hale's pickup truck",
  sound_music: "Knock at the door",
  wardrobe: "Mara's red coat",
  makeup_hair: "Cut on Hale's cheek",
  special_equipment: "Camera crane",
  production_notes: "Night shoot, bring extra lights",
};

export function exampleFor(category: string): string | undefined {
  return CATEGORY_EXAMPLES[category];
}
