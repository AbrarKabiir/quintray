import { Panel } from '../panel/Panel';
import type { Find } from './useFind';

/** Nothing is searched yet. It says what will be kept before anybody chooses. */
export function PickFolders({ find }: { find: Find }) {
  const { does, note, problem } = find;
  return (
    <Panel
      view="find-first"
      title="Search everything you saved"
      aloud={note || 'Search everything you saved'}
      intro="Lectures, slides, code and chats. Choose where Quintray may look."
      action={
        <button type="button" className="main" onClick={() => void does.chooseFolder()}>
          Choose a folder
        </button>
      }
    >
      <div className="zone">
        <b>Drop a folder here</b>
        with everything in it
      </div>
      {problem && (
        <p className="problem" role="alert">
          {problem}
        </p>
      )}
      {note && <p className="left-out">{note}</p>}
      <button type="button" className="link more" onClick={() => void does.chooseFiles()}>
        Add a chat or a single file
      </button>
      <p className="left-out">
        Quintray copies the words it reads into a list on this PC, so that it finds them at once.
        The list is not encrypted. You can have it forgotten at any time.
      </p>
    </Panel>
  );
}
