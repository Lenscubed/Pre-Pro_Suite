// Keeps a storyboard frame's 3D blocking and the overheads made from it in
// step. Both hold the same people, props, and camera, so moving them in one
// moves them in the other. Gear only lives on overheads.

import { readStage, type Stage } from "./blocking";
import { fromStage, planSvg, readPlan, type Plan } from "./overhead";
import { api } from "./api";
import type { Overhead } from "./types";

const CAMERA = "A camera";

/** The frame's stage with the overhead's set and camera placed on it. */
export function stageFromPlan(plan: Plan, stageJson: string): Stage {
  const stage = readStage(stageJson);
  const cam = plan.gear.find((g) => g.kind === "camera" && g.label === CAMERA) ?? plan.gear.find((g) => g.kind === "camera");
  return {
    ...stage,
    // Plans may be Svelte state proxies, so copy through JSON.
    things: JSON.parse(JSON.stringify(plan.set)),
    camera: cam ? { ...stage.camera, x: cam.x, z: cam.z, pan: cam.turn, lens: cam.lens ?? stage.camera.lens } : stage.camera,
  };
}

/** Same things and camera, ignoring key order. */
export function sameStage(a: Stage, b: Stage): boolean {
  return JSON.stringify(readStage(JSON.stringify(a))) === JSON.stringify(readStage(JSON.stringify(b)));
}

/** Draws a stage the way the 3D blocking view saves it, as base64 PNG. */
export async function renderStage(stage: Stage): Promise<string> {
  const { StageView } = await import("./stage3d");
  const canvas = document.createElement("canvas");
  const view = new StageView(canvas);
  try {
    view.update(stage);
    return view.picture(stage);
  } finally {
    view.dispose();
  }
}

/**
 * After an overhead linked to a frame is saved: if its set or camera moved,
 * redraw that frame from the new positions. Returns true when it did.
 */
export async function pushPlanToFrame(planJson: string, frameId: string, stageJson: string): Promise<boolean> {
  if (!stageJson) return false;
  const old = readStage(stageJson);
  const next = stageFromPlan(readPlan(planJson), stageJson);
  if (sameStage(old, next)) return false;
  const png = await renderStage(next);
  // Replacing the picture clears the stored blocking, so it goes back after.
  await api.replaceFrame(frameId, png, false);
  await api.setFrameStage(frameId, JSON.stringify(next));
  return true;
}

/** After a frame's 3D blocking is saved: bring its overheads along. */
export async function pushStageToOverheads(frameId: string, stageJson: string): Promise<void> {
  const linked: Overhead[] = (await api.overheads()).filter((o) => o.frame === frameId);
  for (const o of linked) {
    const plan = fromStage(stageJson, readPlan(o.plan));
    const json = JSON.stringify(plan);
    if (json === JSON.stringify(readPlan(o.plan))) continue;
    await api.updateOverhead(o.id, { plan: json, picture: planSvg(plan) });
  }
}
