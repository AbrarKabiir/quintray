import type { Format, Kind } from '../core/core';
import { facts, nameOf } from '../core/formats';

interface Props {
  label: string;
  targets: readonly Format[];
  /** `null` when several files have different choices. */
  to: Format | null;
  onChoose: (to: Format) => void;
}

/** A video can become a sound or a moving picture too. Then the list says what is what. */
const PARTS: Record<Kind, string> = {
  video: 'Video',
  sound: 'Only the sound',
  picture: 'Moving picture',
};

export function FormatSelect({ label, targets, to, onChoose }: Props) {
  const kinds = [...Map.groupBy(targets, (format) => facts(format).kind)];
  const options = (formats: readonly Format[]) =>
    formats.map((format) => (
      <option key={format} value={format}>
        {nameOf(format)}
      </option>
    ));
  return (
    <select
      aria-label={label}
      value={to ?? ''}
      onChange={(event) => onChoose(event.target.value as Format)}
    >
      {to === null && (
        <option value="" disabled>
          Mixed
        </option>
      )}
      {kinds.length === 1
        ? options(targets)
        : kinds.map(([kind, formats]) => (
            <optgroup key={kind} label={PARTS[kind]}>
              {options(formats)}
            </optgroup>
          ))}
    </select>
  );
}
