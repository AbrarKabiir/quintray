/** Counters for the measurements in SPEC section 6. Read-only for the rest of the app. */
export const stats = {
  house: { frames: 0, calls: 0, triangles: 0, sharpness: 0, moving: false, slowest: 0 },
  air: { frames: 0, scriptMs: 0, count: 0, kind: '', moving: false },
};

if (typeof window !== 'undefined') Object.assign(window, { quintray: stats });
