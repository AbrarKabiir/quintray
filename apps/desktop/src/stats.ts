/** Counters for the measurements in SPEC section 6. Read-only for the rest of the app. */
export const stats = {
  house: {
    frames: 0,
    /** Something has changed, and the frame that shows it is not drawn yet. */
    asked: false,
    /** Which tool and season the light belongs to. */
    light: '',
    calls: 0,
    triangles: 0,
    sharpness: 0,
    moving: false,
    /** Whether the picture of the shadows is kept. At rest it is not. */
    shadows: false,
    slowest: 0,
    /** The cards that were drawn when everything came to rest. */
    belt: [] as { label: string; colour: string; x: number }[],
    /** What stood on the desk of the office at that moment. */
    desk: { papers: [] as string[], bound: false, open: false },
    /** What the scale in the post room showed at that moment. */
    scale: { number: '', size: 0, needle: 0, stamped: false },
    /** The word on the open book of the library, where the glass was, and how many books were out. */
    library: { word: '', lens: [0.5, 0.5] as [number, number], books: 0 },
    /** What stood on the blackboard of the attic, and the cards on the desk. */
    attic: { board: '', answer: '', hand: 0, pile: 0, turned: false, flights: 0 },
  },
  /** How many rows of the list have been drawn. */
  rows: 0,
  /** `wind` is where its strength is going. */
  sound: { state: 'none', wind: 0, notes: [] as string[] },
  air: { frames: 0, scriptMs: 0, count: 0, kind: '', moving: false },
};

if (typeof window !== 'undefined') Object.assign(window, { quintray: stats });
