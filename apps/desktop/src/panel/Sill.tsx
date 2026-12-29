import { seeded } from '../scene/random';

/** What lies on the upper edge of the panel: snow in winter, a garland in summer. */
export function Sill() {
  return (
    <div className="sill" aria-hidden="true">
      <svg className="snow" viewBox="0 0 400 34" preserveAspectRatio="none" role="presentation">
        <path
          fill="#fff"
          d="M3 24C-3 12 14 7 30 9 52 1 84 1 112 6 140 0 178 2 204 6 238 0 272 1 300 7 326 2 356 3 374 9 392 7 402 14 397 24 393 31 386 25 378 24 366 23 362 31 350 28 336 23 318 22 300 24 286 26 280 32 268 27 240 21 206 23 178 24 164 25 160 34 148 28 128 21 96 23 70 24 54 25 50 31 40 27 28 22 12 34 3 24Z"
        />
        <path
          fill="#b9c9e4"
          d="M6 24C20 30 28 19 40 24 50 28 54 22 70 21 96 20 128 18 148 25 160 31 164 22 178 21 206 20 240 18 268 24 280 29 286 23 300 21 318 19 336 20 350 25 362 28 366 20 378 21 386 22 392 28 396 23 393 31 386 25 378 24 366 23 362 31 350 28 336 23 318 22 300 24 286 26 280 32 268 27 240 21 206 23 178 24 164 25 160 34 148 28 128 21 96 23 70 24 54 25 50 31 40 27 28 22 12 34 6 24Z"
        />
      </svg>
      <svg
        className="garland"
        viewBox="0 0 416 50"
        preserveAspectRatio="xMidYMid slice"
        role="presentation"
      >
        <path
          fill="none"
          stroke="#4d7a37"
          strokeWidth="3"
          d="M4 33C60 20 104 38 160 28S268 20 316 31 390 24 412 32"
        />
        {GARLAND}
      </svg>
    </div>
  );
}

const GREENS = ['#5f9a45', '#78b257', '#47803a'];
const PETALS = ['#fff', '#ffb3a6', '#ffd45c'];

function garland() {
  const random = seeded(9);
  return Array.from({ length: 62 }, (_, i) => {
    const x = 5 + i * 6.6;
    const y = 29 + Math.sin(i * 0.42) * 5;
    const turn = (i % 2 ? -1 : 1) * (35 + random() * 50);
    const long = 11 + random() * 6;
    const at = (a: number, b: number) => `${(long * a).toFixed(1)} ${(long * b).toFixed(1)}`;
    return (
      <g key={x}>
        <path
          fill={GREENS[i % 3]}
          transform={`translate(${x.toFixed(1)} ${y.toFixed(1)}) rotate(${turn.toFixed(0)})`}
          d={`M0 0C${at(0.5, -0.42)} ${at(0.9, -0.25)} ${at(1, 0)} ${at(0.9, 0.25)} ${at(0.5, 0.42)} 0 0Z`}
        />
        {i % 8 === 3 && <Flower x={x} y={y - 2} colour={PETALS[Math.floor(i / 8) % 3] ?? ''} />}
      </g>
    );
  });
}

function Flower({ x, y, colour }: { x: number; y: number; colour: string }) {
  const petals = [0, 1, 2, 3, 4].map((k) => k * 1.257);
  return (
    <>
      {petals.map((turn) => (
        <circle
          key={turn}
          cx={(x + Math.cos(turn) * 4.2).toFixed(1)}
          cy={(y + Math.sin(turn) * 4.2).toFixed(1)}
          r="3.5"
          fill={colour}
        />
      ))}
      <circle cx={x.toFixed(1)} cy={y.toFixed(1)} r="2.7" fill="#f2a93c" />
    </>
  );
}

const GARLAND = garland();
