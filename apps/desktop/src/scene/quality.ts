/** How many pixels are drawn per screen pixel. Fewer is faster and softer. */
export const SHARPEST = 1.5;
const SOFTEST = 0.75;
const STEP = 0.25;

const TOO_SLOW = 40; // frames a second, from SPEC section 6
const WINDOW = 24; // frames looked at together
const IN_A_ROW = 2; // slow windows before the picture changes
const START = 24; // frames that do not count, because the page is still loading
const PAUSE = 0.25; // seconds. A gap this long is a pause or a first frame, not slow drawing

export const startingSharpness = (screen: number) => Math.min(screen, SHARPEST);
export const stepDown = (sharpness: number) => Math.max(SOFTEST, sharpness - STEP);

/**
 * For smooth edges the graphics chip keeps every point of the house four times. On a screen of
 * 2560 x 1440 that is 120 MB. With a fifth fewer points in each direction it is a third less, and the
 * house looks the same there (ADR 10).
 */
export const onLargeScreen = (sharpness: number) => Math.max(SOFTEST, sharpness * 0.8);

/** Watches the time between frames of one movement and says when the picture should get softer. */
export class FrameWatch {
  private frames = 0;
  private seconds = 0;
  private resting = true;
  private skip = START;
  private slowWindows = 0;

  /** The house came to rest. The time until the next movement says nothing about speed. */
  pause(): void {
    this.resting = true;
  }

  add(seconds: number): boolean {
    if (this.resting || seconds > PAUSE) {
      this.resting = false;
      return false;
    }
    if (this.skip > 0) {
      this.skip--;
      return false;
    }
    this.frames++;
    this.seconds += seconds;
    if (this.frames < WINDOW) return false;
    this.slowWindows = this.frames / this.seconds < TOO_SLOW ? this.slowWindows + 1 : 0;
    this.frames = 0;
    this.seconds = 0;
    if (this.slowWindows < IN_A_ROW) return false;
    this.slowWindows = 0;
    return true;
  }
}
