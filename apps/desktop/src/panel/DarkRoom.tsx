import type { Tool } from '../scene/seasons';
import { COMING } from '../words';
import { Panel } from './Panel';

/** A room that is not built yet. It says what it will do, and leads back to the one that works. */
export function DarkRoom({ tool, onBack }: { tool: keyof typeof COMING; onBack: () => void }) {
  const { room, version, plans } = COMING[tool];
  return (
    <Panel
      view={tool satisfies Tool}
      title={`The ${room} is still dark`}
      intro={`Its lamp goes on in version ${version}. Then it will:`}
      action={
        <button type="button" className="main" onClick={onBack}>
          Go to Convert
        </button>
      }
    >
      <ul className="plans">
        {plans.map((plan) => (
          <li key={plan}>{plan}</li>
        ))}
      </ul>
    </Panel>
  );
}
