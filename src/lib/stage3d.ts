// Draws a blocking stage (blocking.ts) with three.js: mannequins and props
// made from simple shapes, so there are no model files or licenses involved.
// The look is a clean sketch: flat two-tone shading, ink outlines, paper
// floor, and a sky that shows the time of day.

import * as THREE from "three";
import { aspectRatio, fovs, personHeight, skyOf, type Stage, type Thing } from "./blocking";

const rad = (d: number) => (d * Math.PI) / 180;

const INK = "#2a2723";
/** Outline thickness, in meters. */
const LINE = 0.012;

// Three flat tones per color instead of smooth shading, like marker on paper.
let tones: THREE.DataTexture | null = null;
function toneMap(): THREE.DataTexture {
  if (tones) return tones;
  tones = new THREE.DataTexture(new Uint8Array([120, 120, 120, 255, 200, 200, 200, 255, 255, 255, 255, 255]), 3, 1, THREE.RGBAFormat);
  tones.minFilter = THREE.NearestFilter;
  tones.magFilter = THREE.NearestFilter;
  tones.generateMipmaps = false;
  tones.needsUpdate = true;
  return tones;
}

function mat(color: string, _rough = 0.75): THREE.MeshToonMaterial {
  return new THREE.MeshToonMaterial({ color, gradientMap: toneMap() });
}

const inkMat = new THREE.MeshBasicMaterial({ color: INK, side: THREE.BackSide });

function mesh(geo: THREE.BufferGeometry, m: THREE.Material, x = 0, y = 0, z = 0): THREE.Mesh {
  const o = new THREE.Mesh(geo, m);
  o.position.set(x, y, z);
  o.castShadow = true;
  o.receiveShadow = true;
  // The ink line: the same shape, a hair bigger, showing only its inside.
  geo.computeBoundingBox();
  const size = geo.boundingBox!.getSize(new THREE.Vector3());
  const hull = new THREE.Mesh(geo, inkMat);
  hull.scale.set(1 + (2 * LINE) / Math.max(size.x, 0.01), 1 + (2 * LINE) / Math.max(size.y, 0.01), 1 + (2 * LINE) / Math.max(size.z, 0.01));
  hull.userData.ink = true;
  o.add(hull);
  return o;
}

/** A limb from its top joint down: a capsule hanging below a pivot. */
function limb(len: number, r: number, m: THREE.Material): { pivot: THREE.Group; end: THREE.Group } {
  const pivot = new THREE.Group();
  pivot.add(mesh(new THREE.CapsuleGeometry(r, len - 2 * r, 4, 10), m, 0, -len / 2, 0));
  const end = new THREE.Group();
  end.position.y = -len;
  pivot.add(end);
  return { pivot, end };
}

interface Pose {
  hips: number;
  lt: number; lk: number; rt: number; rk: number;
  la: number; le: number; ra: number; re: number;
  spread: number;
}

function poseOf(t: Thing): Pose {
  const base: Pose = { hips: 0.95, lt: 0, lk: 0, rt: 0, rk: 0, la: 0, le: 0, ra: 0, re: 0, spread: 0.08 };
  switch (t.pose) {
    case "walk":
      return { ...base, lt: 0.38, lk: -0.12, rt: -0.32, rk: -0.4, la: -0.35, le: 0.2, ra: 0.35, re: 0.3 };
    case "sit":
      return { ...base, hips: 0.5, lt: 1.57, lk: -1.57, rt: 1.57, rk: -1.57, la: 0.35, le: 0.6, ra: 0.35, re: 0.6 };
    case "point":
      return { ...base, ra: 1.5, re: 0 };
    case "arms-up":
      return { ...base, la: 2.9, ra: 2.9, spread: 0.25 };
    case "kneel":
      return { ...base, hips: 0.52, lt: 1.57, lk: -1.57, rt: 0, rk: -1.57, la: 0.2, le: 0.3 };
    default:
      return base;
  }
}

/** The torso: a turned shape from waist to shoulders, flatter front to back. */
function torso(m: THREE.Material): THREE.Mesh {
  const profile = [
    [0.0, 0.02], [0.115, 0.04], [0.125, 0.12], [0.14, 0.24], [0.165, 0.36], [0.17, 0.44], [0.155, 0.5], [0.1, 0.55], [0.05, 0.57], [0.0, 0.575],
  ].map(([r, y]) => new THREE.Vector2(r, y));
  const geo = new THREE.LatheGeometry(profile, 20);
  geo.scale(1, 1, 0.66);
  return mesh(geo, m);
}

/** A flat arrow on the floor under a person, pointing where their body faces. */
function facingMark(color: string): THREE.Group {
  const g = new THREE.Group();
  const m = new THREE.MeshBasicMaterial({ color, transparent: true, opacity: 0.55, depthWrite: false });
  const ring = new THREE.Mesh(new THREE.RingGeometry(0.3, 0.33, 40), m);
  const tip = new THREE.Shape([new THREE.Vector2(-0.09, 0.31), new THREE.Vector2(0.09, 0.31), new THREE.Vector2(0, 0.46)]);
  const arrow = new THREE.Mesh(new THREE.ShapeGeometry(tip), m);
  for (const o of [ring, arrow]) {
    o.rotation.x = -Math.PI / 2;
    o.userData.mark = true;
    g.add(o);
  }
  // The shape's +y lies along -z once flat: in front of the person.
  g.position.y = 0.004;
  return g;
}

function person(t: Thing, names: boolean): THREE.Group {
  const g = new THREE.Group();
  const skin = mat(t.color, 0.6);
  const hair = mat("#3a302b");
  const p = poseOf(t);
  g.add(facingMark(t.color));
  const hips = new THREE.Group();
  hips.position.y = p.hips;
  g.add(hips);
  // Pelvis, then the torso up to the shoulders.
  const pelvis = mesh(new THREE.SphereGeometry(0.13, 16, 12), skin, 0, 0.02, 0);
  pelvis.scale.set(1.08, 0.8, 0.78);
  hips.add(pelvis);
  const body = torso(skin);
  body.position.y = 0.02;
  hips.add(body);
  hips.add(mesh(new THREE.CylinderGeometry(0.042, 0.05, 0.1, 12), skin, 0, 0.62, 0));
  const head = new THREE.Group();
  head.position.y = 0.74;
  head.rotation.y = -rad(t.head ?? 0);
  hips.add(head);
  const skull = mesh(new THREE.SphereGeometry(0.1, 20, 16), skin);
  skull.scale.set(0.9, 1.12, 1);
  head.add(skull);
  // Hair over the top and back of the head, so the face shows which way they look.
  const back = mesh(new THREE.SphereGeometry(0.106, 20, 12, 0, Math.PI, 0, Math.PI * 0.62), hair);
  back.scale.set(0.92, 1.12, 1.02);
  head.add(back);
  const top = mesh(new THREE.SphereGeometry(0.107, 20, 8, 0, Math.PI * 2, 0, Math.PI * 0.3), hair);
  top.scale.set(0.92, 1.12, 1.02);
  head.add(top);
  // A small nose in the skin color.
  head.add(mesh(new THREE.SphereGeometry(0.02, 10, 8), skin, 0, -0.01, -0.1));

  for (const side of [-1, 1] as const) {
    const left = side === -1;
    const leg = limb(0.45, 0.075, skin);
    leg.pivot.position.set(0.085 * side, 0, 0);
    leg.pivot.rotation.x = left ? p.lt : p.rt;
    const shin = limb(0.43, 0.055, skin);
    shin.pivot.rotation.x = left ? p.lk : p.rk;
    leg.end.add(shin.pivot);
    const foot = new THREE.Group();
    // Feet stay flat on the floor whatever the knee does.
    foot.rotation.x = -((left ? p.lt : p.rt) + (left ? p.lk : p.rk));
    const sole = mesh(new THREE.CapsuleGeometry(0.042, 0.13, 4, 10), skin, 0, -0.035, -0.06);
    sole.rotation.x = Math.PI / 2;
    sole.scale.set(1.1, 1, 0.75);
    foot.add(sole);
    shin.end.add(foot);
    hips.add(leg.pivot);

    const arm = limb(0.29, 0.05, skin);
    arm.pivot.position.set(0.195 * side, 0.5, 0);
    arm.pivot.rotation.x = (left ? p.la : p.ra) + rad(left ? (t.leftArm ?? 0) : (t.rightArm ?? 0));
    arm.pivot.rotation.z = p.spread * side;
    const fore = limb(0.26, 0.04, skin);
    fore.pivot.rotation.x = left ? p.le : p.re;
    arm.end.add(fore.pivot);
    const hand = mesh(new THREE.CapsuleGeometry(0.035, 0.06, 4, 8), skin, 0, -0.05, 0);
    hand.scale.set(0.75, 1, 1);
    fore.end.add(hand);
    hips.add(arm.pivot);
  }

  if (names && t.label) {
    const sprite = label(t.label, t.color);
    sprite.position.y = personHeight({ ...t, scale: 1 }).top + 0.28;
    g.add(sprite);
  }
  return g;
}

function label(text: string, color: string): THREE.Sprite {
  const c = document.createElement("canvas");
  const ctx = c.getContext("2d")!;
  const font = "700 44px system-ui, sans-serif";
  ctx.font = font;
  const w = Math.ceil(ctx.measureText(text).width) + 36;
  c.width = w;
  c.height = 64;
  ctx.font = font;
  ctx.fillStyle = "rgba(255,255,255,0.92)";
  ctx.beginPath();
  ctx.roundRect(0, 0, w, 64, 18);
  ctx.fill();
  ctx.fillStyle = color;
  ctx.textBaseline = "middle";
  ctx.fillText(text, 18, 34);
  const tex = new THREE.CanvasTexture(c);
  tex.colorSpace = THREE.SRGBColorSpace;
  const s = new THREE.Sprite(new THREE.SpriteMaterial({ map: tex, depthTest: false }));
  s.scale.set((0.32 * w) / 64, 0.32, 1);
  s.renderOrder = 10;
  return s;
}

function prop(t: Thing): THREE.Group {
  const g = new THREE.Group();
  const m = mat(t.color);
  const dark = mat("#6b655d");
  const legs = (w: number, d: number, h: number, r: number) => {
    for (const [x, z] of [[-1, -1], [1, -1], [-1, 1], [1, 1]]) g.add(mesh(new THREE.CylinderGeometry(r, r, h, 8), dark, (x * w) / 2, h / 2, (z * d) / 2));
  };
  switch (t.kind) {
    case "box":
      g.add(mesh(new THREE.BoxGeometry(0.6, 0.6, 0.6), m, 0, 0.3, 0));
      break;
    case "chair":
      g.add(mesh(new THREE.BoxGeometry(0.46, 0.05, 0.46), m, 0, 0.45, 0));
      g.add(mesh(new THREE.BoxGeometry(0.46, 0.5, 0.05), m, 0, 0.72, 0.21));
      legs(0.4, 0.4, 0.43, 0.02);
      break;
    case "table":
      g.add(mesh(new THREE.BoxGeometry(1.4, 0.05, 0.8), m, 0, 0.74, 0));
      legs(1.28, 0.68, 0.72, 0.03);
      break;
    case "door": {
      g.add(mesh(new THREE.BoxGeometry(0.08, 2.1, 0.14), dark, -0.5, 1.05, 0));
      g.add(mesh(new THREE.BoxGeometry(0.08, 2.1, 0.14), dark, 0.5, 1.05, 0));
      g.add(mesh(new THREE.BoxGeometry(1.08, 0.08, 0.14), dark, 0, 2.14, 0));
      const hinge = new THREE.Group();
      hinge.position.set(-0.46, 0, 0);
      hinge.rotation.y = 0.55;
      hinge.add(mesh(new THREE.BoxGeometry(0.9, 2.04, 0.04), m, 0.45, 1.03, 0));
      g.add(hinge);
      break;
    }
    case "car": {
      g.add(mesh(new THREE.BoxGeometry(1.8, 0.62, 4.4), m, 0, 0.62, 0));
      g.add(mesh(new THREE.BoxGeometry(1.6, 0.55, 2.2), mat("#7f8a94", 0.3), 0, 1.2, 0.25));
      for (const [x, z] of [[-1, -1], [1, -1], [-1, 1], [1, 1]]) {
        const w = mesh(new THREE.CylinderGeometry(0.33, 0.33, 0.24, 18), mat("#2c2a28"), x * 0.82, 0.33, z * 1.4);
        w.rotation.z = Math.PI / 2;
        g.add(w);
      }
      break;
    }
    case "wall":
      g.add(mesh(new THREE.BoxGeometry(3, 2.6, 0.12), m, 0, 1.3, 0));
      break;
  }
  return g;
}

export function buildThing(t: Thing, names: boolean): THREE.Group {
  const g = t.kind === "person" ? person(t, names) : prop(t);
  g.position.set(t.x, 0, t.z);
  g.rotation.y = -rad(t.turn);
  g.scale.setScalar(t.scale);
  return g;
}

function dispose(o: THREE.Object3D) {
  o.traverse((x) => {
    if (x instanceof THREE.Mesh || x instanceof THREE.Sprite) {
      if (!x.userData.ink) x.geometry?.dispose();
      const m = x.material as THREE.Material & { map?: THREE.Texture };
      m.map?.dispose();
      m.dispose();
    }
  });
}

/** One stage view: a renderer, the floor, lights, and the placed things. */
export class StageView {
  renderer: THREE.WebGLRenderer;
  scene = new THREE.Scene();
  camera = new THREE.PerspectiveCamera(40, 16 / 9, 0.05, 200);
  private objects = new Map<string, { key: string; obj: THREE.Group }>();

  private sky: THREE.Mesh;
  private skyName = "?";
  private sun: THREE.DirectionalLight;
  private fill: THREE.HemisphereLight;

  constructor(canvas: HTMLCanvasElement) {
    this.renderer = new THREE.WebGLRenderer({ canvas, antialias: true, preserveDrawingBuffer: true });
    this.renderer.shadowMap.enabled = true;
    this.renderer.shadowMap.type = THREE.PCFSoftShadowMap;
    this.renderer.outputColorSpace = THREE.SRGBColorSpace;
    // A dome around everything, shaded from the horizon up.
    this.sky = new THREE.Mesh(
      new THREE.SphereGeometry(150, 32, 16),
      new THREE.ShaderMaterial({
        side: THREE.BackSide,
        depthWrite: false,
        fog: false,
        uniforms: { top: { value: new THREE.Color() }, horizon: { value: new THREE.Color() } },
        vertexShader: "varying vec3 v; void main() { v = normalize(position); gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0); }",
        fragmentShader:
          "uniform vec3 top;\nuniform vec3 horizon;\nvarying vec3 v;\nvoid main() {\n  float k = pow(clamp(v.y, 0.0, 1.0), 0.55);\n  gl_FragColor = vec4(mix(horizon, top, k), 1.0);\n  #include <colorspace_fragment>\n}",
      }),
    );
    this.scene.add(this.sky);
    this.scene.fog = new THREE.Fog("#eceae4", 30, 110);
    this.fill = new THREE.HemisphereLight(0xffffff, 0x8d877f, 1.7);
    this.scene.add(this.fill);
    this.sun = new THREE.DirectionalLight(0xffffff, 1.6);
    this.sun.position.set(6, 12, 8);
    this.sun.castShadow = true;
    this.sun.shadow.mapSize.set(2048, 2048);
    Object.assign(this.sun.shadow.camera, { left: -14, right: 14, top: 14, bottom: -14, near: 1, far: 40 });
    this.sun.shadow.bias = -0.0005;
    this.scene.add(this.sun);
    // Paper floor with pencil grid lines.
    const floor = new THREE.Mesh(new THREE.PlaneGeometry(240, 240), new THREE.MeshToonMaterial({ color: "#f1ede4", gradientMap: toneMap() }));
    floor.rotation.x = -Math.PI / 2;
    floor.receiveShadow = true;
    this.scene.add(floor);
    const grid = new THREE.GridHelper(40, 40, 0x9c9486, 0xb9b2a5);
    grid.position.y = 0.002;
    this.scene.add(grid);
    this.camera.rotation.order = "YXZ";
    this.setSky("");
  }

  private setSky(name: string) {
    if (name === this.skyName) return;
    this.skyName = name;
    const k = skyOf(name);
    const m = this.sky.material as THREE.ShaderMaterial;
    (m.uniforms.top.value as THREE.Color).set(k.top);
    (m.uniforms.horizon.value as THREE.Color).set(k.horizon);
    (this.scene.fog as THREE.Fog).color.set(k.horizon);
    this.sun.color.set(k.sun);
    this.sun.intensity = k.sunLevel;
    this.fill.intensity = k.fill;
    // A low sun for golden hour, dawn, and dusk; high at midday.
    const low = name === "golden" || name === "dawn" || name === "dusk";
    this.sun.position.set(low ? 12 : 6, low ? 4 : 12, low ? 4 : 8);
  }

  /** Brings the scene in line with the stage; only changed things are rebuilt. */
  update(stage: Stage) {
    const seen = new Set<string>();
    for (const t of stage.things) {
      seen.add(t.id);
      // Moving or turning a thing only moves it; other changes rebuild it.
      const { x, z, turn, ...shape } = t;
      const key = JSON.stringify(shape) + (stage.names ? "n" : "");
      const old = this.objects.get(t.id);
      if (old?.key === key) {
        old.obj.position.set(x, 0, z);
        old.obj.rotation.y = -rad(turn);
        continue;
      }
      if (old) {
        this.scene.remove(old.obj);
        dispose(old.obj);
      }
      const obj = buildThing(t, stage.names);
      this.scene.add(obj);
      this.objects.set(t.id, { key, obj });
    }
    for (const [id, o] of this.objects) {
      if (!seen.has(id)) {
        this.scene.remove(o.obj);
        dispose(o.obj);
        this.objects.delete(id);
      }
    }
    this.setSky(stage.sky ?? "");
    const c = stage.camera;
    this.camera.position.set(c.x, c.height, c.z);
    this.sky.position.set(c.x, 0, c.z);
    this.camera.rotation.set(rad(c.tilt), -rad(c.pan), -rad(c.roll));
    this.camera.fov = (fovs(c).v * 180) / Math.PI;
    this.camera.aspect = aspectRatio(c.aspect);
    this.camera.updateProjectionMatrix();
  }

  render(width: number, height: number) {
    const c = this.renderer.domElement;
    const dpr = this.renderer.getPixelRatio();
    if (c.width !== Math.floor(width * dpr) || c.height !== Math.floor(height * dpr)) this.renderer.setSize(width, height, false);
    this.renderer.render(this.scene, this.camera);
  }

  /** The view as a PNG, `width` pixels wide, base64 without the data: prefix. */
  picture(stage: Stage, width = 1600): string {
    const h = Math.round(width / aspectRatio(stage.camera.aspect));
    const dpr = this.renderer.getPixelRatio();
    this.renderer.setPixelRatio(1);
    this.render(width, h);
    const url = this.renderer.domElement.toDataURL("image/png");
    this.renderer.setPixelRatio(dpr);
    return url.slice(url.indexOf(",") + 1);
  }

  dispose() {
    for (const o of this.objects.values()) dispose(o.obj);
    this.sky.geometry.dispose();
    (this.sky.material as THREE.Material).dispose();
    this.objects.clear();
    this.renderer.dispose();
  }
}
