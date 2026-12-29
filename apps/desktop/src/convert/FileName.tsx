const letters = new Intl.Segmenter(undefined, { granularity: 'grapheme' });

const LONG = 14;
const END = 8;

/**
 * When there is no room for a whole name, its ending goes first, because the sheet beside it shows
 * the type. Then the middle goes: "part 1" and "part 2" differ only at the end.
 */
export function FileName({ name }: { name: string }) {
  const dot = name.lastIndexOf('.');
  const stem = dot > 0 ? name.slice(0, dot) : name;
  const all = [...letters.segment(stem)].map(({ segment }) => segment);
  const cut = all.length > LONG ? all.length - END : 0;
  return (
    <strong title={name}>
      <span className="for-ears">{name}</span>
      <span aria-hidden="true" className="stem">
        {cut > 0 && <span>{all.slice(0, cut).join('')}</span>}
        <span className={cut > 0 ? 'end' : undefined}>{all.slice(cut).join('')}</span>
      </span>
      <span aria-hidden="true">{name.slice(stem.length)}</span>
    </strong>
  );
}
