import { type ReactNode, useState } from 'react';
import type { Core } from '../core/core';
import { EngineList } from '../engines/EngineList';
import { useEngines } from '../engines/useEngines';
import { Panel } from '../panel/Panel';
import { Switch } from '../panel/Switch';
import type { Season } from '../scene/seasons';
import type { Choices } from './useSettings';

interface Props {
  core: Core;
  choices: Choices;
  onSeason: (season: Season) => void;
  onEngine: () => void;
  /** The way to the limits and the pattern of names. */
  onRules: () => void;
  /** The name of the tool behind it. */
  back: string;
  onBack: () => void;
}

export function SettingsPanel({ core, choices, onSeason, onEngine, onRules, back, onBack }: Props) {
  const { settings, unsaved, change } = choices;
  const { engines } = useEngines(core);
  const office = engines?.office;
  // Kept when the person goes back to "Next to the original", to have it at hand again.
  const [folder, setFolder] = useState(settings.folder);

  const chooseFolder = async () => {
    const chosen = await core.chooseFolder('save');
    if (!chosen) return;
    setFolder(chosen);
    change({ folder: chosen });
  };

  return (
    <Panel
      view="settings"
      title="Settings"
      onClose={onBack}
      action={
        <button type="button" className="main" onClick={onBack}>
          Back to {back}
        </button>
      }
    >
      {unsaved && (
        <p className="problem" role="alert">
          Windows did not let Quintray save this, so it only counts until you close the window.
        </p>
      )}
      <fieldset>
        <legend>Save new files</legend>
        <Choice
          group="folder"
          chosen={settings.folder === null}
          onChoose={() => change({ folder: null })}
        >
          Next to the original
        </Choice>
        <Choice
          group="folder"
          chosen={settings.folder !== null}
          onChoose={() => (folder ? change({ folder }) : void chooseFolder())}
        >
          In one folder
        </Choice>
        {settings.folder !== null && (
          <div className="folder">
            <small>{settings.folder}</small>
            <button type="button" className="link" onClick={chooseFolder}>
              Choose another folder
            </button>
          </div>
        )}
      </fieldset>
      <fieldset>
        <legend>Season</legend>
        <div className="side-by-side">
          {(['winter', 'summer'] as const).map((season) => (
            <Choice
              key={season}
              group="season"
              chosen={settings.season === season}
              onChoose={() => onSeason(season)}
            >
              {season === 'winter' ? 'Winter' : 'Summer'}
            </Choice>
          ))}
        </div>
      </fieldset>
      <Switch
        name="Sound"
        about="Wind outside, and a soft note when a file is ready."
        on={settings.sound}
        onSwitch={(sound) => change({ sound })}
      />
      {settings.sound && (
        <label className="volume">
          Volume
          <input
            type="range"
            min={0}
            max={1}
            step={0.05}
            value={settings.volume}
            onChange={(event) => change({ volume: event.target.valueAsNumber })}
          />
        </label>
      )}
      {office && (office.word || office.excel || office.powerpoint) && (
        <Switch
          name="Use Microsoft Office"
          about="For Word files and their PDFs. Office may connect to Microsoft by itself."
          on={settings.microsoft === true}
          onSwitch={(microsoft) => change({ microsoft })}
        />
      )}
      <h3>For sending</h3>
      <button type="button" className="link more" onClick={onRules}>
        Limits and names of assignments
      </button>
      <h3>Engines and licences</h3>
      <EngineList engines={engines} licences onEngine={onEngine} />
      <p className="licence">
        Quintray {__VERSION__} is free software under the GPL, version 3 or later. The engines are
        programs of their own.
      </p>
      <button type="button" className="link more" onClick={core.showLicences}>
        Show the licences
      </button>
    </Panel>
  );
}

interface ChoiceProps {
  group: string;
  chosen: boolean;
  onChoose: () => void;
  children: ReactNode;
}

function Choice({ group, chosen, onChoose, children }: ChoiceProps) {
  return (
    <label className="choice">
      <input type="radio" name={group} checked={chosen} onChange={onChoose} />
      {children}
    </label>
  );
}
