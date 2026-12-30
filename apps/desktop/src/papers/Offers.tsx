import { type Wanted, wantedName } from './papers';

interface Props {
  offers: readonly Wanted[];
  wanted: Wanted;
  onWant: (wanted: Wanted) => void;
}

/** What can be done with these papers, as one group: arrow keys move in it. */
export function Offers({ offers, wanted, onWant }: Props) {
  return (
    <fieldset className="offers">
      <legend className="for-ears">What to do</legend>
      {offers.map((offer) => (
        <label key={offer}>
          <input
            type="radio"
            name="offer"
            checked={offer === wanted}
            onChange={() => onWant(offer)}
          />
          <span>{wantedName(offer)}</span>
        </label>
      ))}
    </fieldset>
  );
}
