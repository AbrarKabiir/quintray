/** Where the camera stands, so that the house fills the space the panel leaves free. */

export const LENS = 26; // degrees
export const LOOK_AT_HEIGHT = 2.02;

export interface View {
  /** How far the camera is moved to the right, which puts the house left of the panel. */
  aside: number;
  back: number;
}

export function viewFor(width: number, height: number, panel: number): View {
  const free = Math.max(0.42, (width - panel) / height);
  const back = Math.max(14.4, 12.4 / free);
  const visible = 2 * Math.tan((LENS / 2) * (Math.PI / 180)) * back * (width / height);
  return { back, aside: (visible * panel) / width / 2 - 0.5 };
}
