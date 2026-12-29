import type { Season } from '../scene/seasons';
import { stats } from '../stats';

/** One when a file has passed, two when the job is done. */
export type Note = 'one' | 'two';

/** Seconds. */
const ROUND = 6;
const IN = 2.5;
const OUT = 2;
const NOTE = 2.3;

const WIND = 0.22;
/** Above this many Hertz the wind is cut off. Higher sounds lighter. */
const TONE: Record<Season, number> = { winter: 420, summer: 720 };
const NOTES: Record<Note, [hertz: number, after: number][]> = {
  one: [[659.25, 0]],
  two: [
    [523.25, 0],
    [783.99, 0.16],
  ],
};
/** A hundred photos are ready within seconds. They do not get a hundred notes. */
const APART = 1200; // milliseconds

/** Ears do not hear in a straight line. 0.6 is the volume the sounds were made for. */
const level = (volume: number) => (volume / 0.6) ** 1.5;

function fade(value: AudioParam, to: number, seconds: number, now: number): void {
  value.cancelScheduledValues(now);
  value.setValueAtTime(value.value, now);
  value.linearRampToValueAtTime(to, now + seconds);
}

/** Wind is noise with its high parts taken away, slowly more and less. */
function wind(context: BaseAudioContext, season: Season, to: AudioNode) {
  const { sampleRate } = context;
  const buffer = context.createBuffer(1, sampleRate * ROUND, sampleRate);
  const samples = buffer.getChannelData(0);
  let value = 0;
  for (let i = 0; i < samples.length; i++) {
    value = (value + (Math.random() * 2 - 1) * 0.02) / 1.02;
    samples[i] = value * 3.2;
  }
  // The start is blended with what follows the end, so that the round has no seam.
  const seam = 4000;
  const end = samples.length - seam;
  for (let i = 0; i < seam; i++) {
    const share = i / seam;
    samples[i] = (samples[i] ?? 0) * share + (samples[end + i] ?? 0) * (1 - share);
  }
  const source = new AudioBufferSourceNode(context, {
    buffer,
    loop: true,
    loopEnd: end / sampleRate,
  });
  const filter = new BiquadFilterNode(context, { type: 'lowpass', frequency: TONE[season] });
  const slow = new OscillatorNode(context, { frequency: 0.07 });
  const swell = new GainNode(context, { gain: 180 });
  const strength = new GainNode(context, { gain: 0 });
  slow.connect(swell).connect(filter.frequency);
  source.connect(filter).connect(strength).connect(to);
  source.start();
  slow.start();
  return { strength: strength.gain, tone: filter.frequency };
}

function ring(context: BaseAudioContext, note: Note, to: AudioNode): void {
  for (const [hertz, after] of NOTES[note]) {
    const at = context.currentTime + after;
    const tone = new OscillatorNode(context, { frequency: hertz });
    const loud = new GainNode(context, { gain: 0 });
    loud.gain.setValueAtTime(0, at);
    loud.gain.linearRampToValueAtTime(0.05, at + 0.02);
    loud.gain.exponentialRampToValueAtTime(0.0001, at + NOTE - 0.1);
    loud.gain.linearRampToValueAtTime(0, at + NOTE);
    tone.connect(loud).connect(to);
    tone.start(at);
    tone.stop(at + NOTE);
  }
}

/** One sound by itself, for the tests. */
export function soundFor(context: BaseAudioContext, what: Season | Note, volume: number): void {
  const master = new GainNode(context, { gain: level(volume) });
  master.connect(context.destination);
  if (what === 'one' || what === 'two') ring(context, what, master);
  else wind(context, what, master).strength.value = WIND;
}

export interface Wish {
  on: boolean;
  /** From 0 to 1. */
  volume: number;
  season: Season;
  /** The wind rests when the snow does. */
  blows: boolean;
}

const SILENT: Wish = { on: false, volume: 0, season: 'winter', blows: false };

/** A context that was closed in the meantime cannot start any more, and need not. */
const start = (context: AudioContext) => context.resume().catch(() => {});

/** All sounds of the app. Nothing exists until they are asked for, nothing runs while it is quiet. */
export class Sound {
  private wish = SILENT;
  private parts: ReturnType<typeof this.build> | null = null;
  private sleep: ReturnType<typeof setTimeout> | undefined;
  private rang = Number.NEGATIVE_INFINITY;

  private build() {
    const context = new AudioContext();
    const master = new GainNode(context, { gain: 0 });
    master.connect(context.destination);
    context.addEventListener('statechange', () => {
      stats.sound.state = context.state;
    });
    stats.sound.state = context.state;
    return { context, master, wind: wind(context, this.wish.season, master) };
  }

  update(wish: Wish): void {
    const before = this.wish;
    const same = (Object.keys(wish) as (keyof Wish)[]).every((key) => wish[key] === before[key]);
    this.wish = wish;
    if (!wish.on && !this.parts) return;
    this.parts ??= this.build();
    const { context, master, wind: air } = this.parts;
    // The browser starts no sound before the first click or key, so it may have to be asked again.
    if (wish.on && wish.blows && context.state !== 'running') void start(context);
    if (same) return;

    const now = context.currentTime;
    const blows = wish.on && wish.blows;
    if (wish.on !== before.on || wish.volume !== before.volume) {
      fade(master.gain, wish.on ? level(wish.volume) : 0, wish.on ? 0.1 : 0.6, now);
    }
    if (wish.season !== before.season) air.tone.setTargetAtTime(TONE[wish.season], now, 1);
    if (blows !== (before.on && before.blows)) {
      fade(air.strength, blows ? WIND : 0, blows ? IN : OUT, now);
      stats.sound.wind = blows ? WIND : 0;
      if (!blows) this.sleepAfter(OUT);
    }
    if (blows) clearTimeout(this.sleep);
  }

  ring(note: Note): void {
    if (!this.wish.on || !this.parts) return;
    if (note === 'one') {
      const now = performance.now();
      if (now - this.rang < APART) return;
      this.rang = now;
    }
    stats.sound.notes.push(note);
    const { context, master } = this.parts;
    void start(context).then(() => context.state === 'running' && ring(context, note, master));
    if (!this.wish.blows) this.sleepAfter(NOTE);
  }

  /** Being quiet is not enough: a running context computes silence all the time. */
  private sleepAfter(seconds: number): void {
    clearTimeout(this.sleep);
    this.sleep = setTimeout(() => void this.parts?.context.suspend(), seconds * 1000 + 200);
  }

  close(): void {
    clearTimeout(this.sleep);
    void this.parts?.context.close();
    this.parts = null;
    this.wish = SILENT;
  }
}
