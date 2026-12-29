/** Someone who has not touched anything for this long is away. */
export const AWAY_AFTER = 45_000;

export interface Around {
  focused: boolean;
  visible: boolean;
  /** The graphics chip is needed for a job. */
  busy: boolean;
  /** Windows asks for reduced motion. */
  still: boolean;
}

/** Decides how strongly the air moves, from 0 (nothing is drawn) to 1. It never stops in one jerk. */
export class Rest {
  private touched = 0;
  constructor(private flow: number) {}

  touch(now: number): void {
    this.touched = now;
  }

  wanted(now: number, around: Around): boolean {
    const { focused, visible, busy, still } = around;
    return focused && visible && !busy && !still && now - this.touched < AWAY_AFTER;
  }

  step(seconds: number, now: number, around: Around): number {
    if (around.still) {
      this.flow = 0;
      return 0;
    }
    const goal = this.wanted(now, around) ? 1 : 0;
    this.flow += (goal - this.flow) * Math.min(1, seconds * (goal ? 1.6 : 1.1));
    if (goal === 0 && this.flow < 0.02) this.flow = 0;
    return this.flow;
  }
}
