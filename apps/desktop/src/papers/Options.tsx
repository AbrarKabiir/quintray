import type { ReactNode } from 'react';
import { Switch } from '../panel/Switch';
import type { Choices } from './papers';
import type { Papers } from './usePapers';

const DPI = [
  [72, 'small'],
  [150, 'for a screen'],
  [300, 'for paper'],
] as const;

/** The few things that can be chosen for the work that was picked. */
export function Options({ papers }: { papers: Papers }) {
  const { wanted, choices, does, languages } = papers;
  const { choose } = does;
  switch (wanted) {
    case 'shrink':
      return (
        <Switch
          name="As small as possible"
          about="Photos lose some sharpness."
          on={choices.smallest}
          onSwitch={(smallest) => choose({ smallest })}
        />
      );
    case 'pictures':
      return (
        <div className="options">
          <label>
            Type
            <select
              value={choices.to}
              onChange={(event) => choose({ to: event.target.value as Choices['to'] })}
            >
              <option value="jpg">JPG</option>
              <option value="png">PNG</option>
            </select>
          </label>
          <label>
            Sharp enough
            <select
              className="wide"
              value={choices.dpi}
              onChange={(event) => choose({ dpi: Number(event.target.value) as Choices['dpi'] })}
            >
              {DPI.map(([dpi, name]) => (
                <option key={dpi} value={dpi}>
                  {name}
                </option>
              ))}
            </select>
          </label>
        </div>
      );
    case 'split':
      return (
        <fieldset className="options">
          <legend className="for-ears">Where to cut</legend>
          <Radio group="cut" on={choices.cut === 'every'} onChoose={() => choose({ cut: 'every' })}>
            After every
            <input
              type="number"
              aria-label="Pages in each part"
              min={1}
              max={9999}
              value={choices.every}
              onClick={() => choose({ cut: 'every' })}
              onChange={(event) => {
                const every = Math.floor(event.target.valueAsNumber);
                if (every >= 1 && every <= 9999) choose({ cut: 'every', every });
              }}
            />
            {choices.every === 1 ? 'page' : 'pages'}
          </Radio>
          <Radio group="cut" on={choices.cut === 'at'} onChoose={() => choose({ cut: 'at' })}>
            Parts
            <input
              type="text"
              aria-label="Pages of each part, such as 1-3, 4-12"
              placeholder="1-3, 4-12"
              value={choices.at}
              onClick={() => choose({ cut: 'at' })}
              onChange={(event) => choose({ cut: 'at', at: event.target.value })}
            />
          </Radio>
        </fieldset>
      );
    case 'read': {
      const toggle = (code: string) => {
        const { languages: chosen } = choices;
        const has = chosen.includes(code);
        choose({ languages: has ? chosen.filter((one) => one !== code) : [...chosen, code] });
      };
      return (
        <div className="options">
          <fieldset>
            <legend>Written in</legend>
            <div className="side-by-side">
              {languages.map(({ code, name }) => (
                <label className="choice" key={code}>
                  <input
                    type="checkbox"
                    checked={choices.languages.includes(code)}
                    onChange={() => toggle(code)}
                  />
                  {name}
                </label>
              ))}
            </div>
            <button type="button" className="link" onClick={papers.showLanguages}>
              Add a language
            </button>
          </fieldset>
          <Switch
            name="Keep it a PDF"
            about="It looks like the scan, and you can search it."
            on={choices.searchable}
            onSwitch={(searchable) => choose({ searchable })}
          />
        </div>
      );
    }
    default:
      return null;
  }
}

interface RadioProps {
  group: string;
  on: boolean;
  onChoose: () => void;
  children: ReactNode;
}

function Radio({ group, on, onChoose, children }: RadioProps) {
  return (
    <label className="choice">
      <input type="radio" name={group} checked={on} onChange={onChoose} />
      {children}
    </label>
  );
}
