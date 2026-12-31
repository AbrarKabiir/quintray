import type { Limit } from '../core/core';
import { aimAt, inWords, LAST, stepOf } from './aim';
import type { Share } from './useShare';

/** Short enough for a button. */
const least = (limit: Limit) => inWords(limit).replace(', ', ' and ');

/** Where it is going. The limit of that place stands in large letters, and can be written over. */
export function Limits({ share }: { share: Share }) {
  const { desk, limits, field, wrong, does } = share;
  const step = stepOf(desk.aim);
  return (
    <>
      <fieldset className="offers places">
        <legend className="for-ears">Where it is going</legend>
        {limits.map((limit) => (
          <label key={limit.name}>
            <input
              type="radio"
              name="place"
              checked={limit.name === desk.place}
              onChange={() => does.aim(limit, limit.name)}
            />
            <span>
              {limit.name}
              <small>{least(limit)}</small>
            </span>
          </label>
        ))}
      </fieldset>
      <div className={field.length > 9 ? 'aim long' : 'aim'}>
        <label htmlFor="limit">At most</label>
        <input
          id="limit"
          type="text"
          autoComplete="off"
          spellCheck={false}
          value={field}
          aria-invalid={wrong !== ''}
          aria-describedby={wrong ? 'waits' : undefined}
          onChange={(event) => does.write(event.target.value)}
          onFocus={(event) => event.target.select()}
          onBlur={does.written}
        />
        <input
          type="range"
          aria-label="Limit"
          min={0}
          max={LAST}
          value={step}
          aria-valuetext={step === LAST ? 'any size' : inWords(aimAt(step))}
          onChange={(event) => does.aim(aimAt(event.target.valueAsNumber))}
        />
      </div>
    </>
  );
}
