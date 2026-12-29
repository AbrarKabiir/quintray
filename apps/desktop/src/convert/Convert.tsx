import { Panel } from '../panel/Panel';

export function Convert() {
  return (
    <Panel
      view="convert"
      title="Bring something in"
      intro="Photos, videos, sound. They never leave this PC."
      action={
        <button type="button" className="main">
          Choose files
        </button>
      }
    >
      <div className="zone">
        <b>Drop files here</b>
        or press Ctrl V to paste
      </div>
    </Panel>
  );
}
