/** A spring is the only thing that moves the house. When every spring rests, nothing is drawn. */
export interface Spring {
  /** Where it is, where it wants to be, and how fast it is going. */
  x: number;
  target: number;
  v: number;
  readonly stiffness: number;
  readonly damping: number;
  /** A distance that nobody can see. When less than this is left to go, the spring is done. */
  readonly unseen: number;
}

// About 0.15 pixels of the house. Springs that turn or light something have their own.
const UNSEEN = 0.0012;

// After a pause (a hidden window, a busy moment) the house goes on where it was. It does not jump.
const LONGEST_STEP = 0.034;

export class Springs {
  private readonly all: Spring[] = [];

  add(x: number, stiffness = 30, damping = 9.5, unseen = UNSEEN): Spring {
    const spring: Spring = { x, target: x, v: 0, stiffness, damping, unseen };
    this.all.push(spring);
    return spring;
  }

  /** Moves every spring on by `seconds`. True while at least one is still moving. */
  step(seconds: number): boolean {
    const half = Math.min(LONGEST_STEP, seconds) / 2;
    let moving = false;
    for (const s of this.all) {
      // Two small steps are more stable than one big one.
      for (let i = 0; i < 2; i++) {
        s.v += (-s.stiffness * (s.x - s.target) - s.damping * s.v) * half;
        s.x += s.v * half;
      }
      // How far its speed alone would still carry it.
      const coasting = Math.abs(s.v) / (s.damping / 2);
      if (coasting > s.unseen || Math.abs(s.x - s.target) > s.unseen) {
        moving = true;
      } else {
        s.x = s.target;
        s.v = 0;
      }
    }
    return moving;
  }

  /** For reduced motion: everything is where it should be, at once. */
  jump(): void {
    for (const s of this.all) {
      s.x = s.target;
      s.v = 0;
    }
  }
}
