import type { BeltFile } from '../scene/belt';

/** While the house moves, the encoder is up to half as fast. So in a long batch it seldom moves. */
export const HOLD = 20_000; // milliseconds
/** When nothing has changed for this long, the house may follow. Quick photos never let it. */
export const CALM = 1000;
/** How often it may do that in one batch. Short clips would do it for ever. */
export const EXTRAS = 3;

export const looksTheSame = (a: readonly BeltFile[], b: readonly BeltFile[]) =>
  a.length === b.length &&
  a.every((file, i) => {
    const other = b[i];
    return file.id === other?.id && file.state === other.state && file.label === other.label;
  });

/** Decides when the belt may follow the list. */
export class Pace {
  private last = Number.NEGATIVE_INFINITY;
  private extras = EXTRAS;
  private next: readonly BeltFile[] = [];
  private changed = 0;
  private busy = false;

  /** Milliseconds until the house may show `next`. What the person did shows at once. */
  wait(now: number, shown: readonly BeltFile[], next: readonly BeltFile[], busy: boolean): number {
    if (!looksTheSame(this.next, next)) {
      this.next = next;
      this.changed = now;
    }
    this.busy = busy;
    if (!busy) {
      this.last = Number.NEGATIVE_INFINITY;
      this.extras = EXTRAS;
    }
    if (shown.length !== next.length) return 0;
    const calm = this.extras > 0 ? this.changed + CALM : Number.POSITIVE_INFINITY;
    return Math.max(0, Math.min(this.last + HOLD, calm) - now);
  }

  moved(now: number): void {
    if (!this.busy) return;
    if (now - this.last < HOLD) this.extras--;
    this.last = now;
  }
}
