// Yjs updates travel to the Rust core as base64 text.

export function toBase64(bytes: Uint8Array): string {
  let s = "";
  const chunk = 0x8000;
  for (let i = 0; i < bytes.length; i += chunk) {
    s += String.fromCharCode(...bytes.subarray(i, i + chunk));
  }
  return btoa(s);
}

export function fromBase64(text: string): Uint8Array {
  const s = atob(text);
  const out = new Uint8Array(s.length);
  for (let i = 0; i < s.length; i++) out[i] = s.charCodeAt(i);
  return out;
}

/**
 * Raw bytes from the app, whatever shape they arrive in. Some systems
 * (Linux among them) hand them over as a plain list of numbers rather than
 * binary; put straight into a File, that list turned into text like
 * "37,80,68,70,…", so an imported script was a page of numbers.
 */
export function pickedBytes(raw: ArrayBuffer | ArrayBufferView | number[]): Uint8Array<ArrayBuffer> {
  if (raw instanceof ArrayBuffer) return new Uint8Array(raw);
  if (ArrayBuffer.isView(raw)) return new Uint8Array(raw.buffer.slice(raw.byteOffset, raw.byteOffset + raw.byteLength) as ArrayBuffer);
  return Uint8Array.from(raw);
}
