import { Dialog } from './Dialog';
import type { Asked } from './useClosing';

/** The person wants to close the window while files are converted. The safe answer comes first. */
export function Closing({ asked }: { asked: Asked }) {
  const { files, ready, keep, stop } = asked;
  const question =
    files === 1
      ? '1 file is still converting. Stop it?'
      : `${files} files are still converting. Stop them?`;
  const safe = files === 1 ? 'Your original is safe.' : 'Your originals are safe.';
  return (
    <Dialog className="closing" label={question} onClose={keep}>
      <h2>{question}</h2>
      <p>{ready ? `What is ready stays. ${safe}` : safe}</p>
      <div>
        <button type="button" className="main" onClick={keep}>
          Keep converting
        </button>
        <button type="button" className="soft" onClick={stop}>
          Stop and close
        </button>
      </div>
    </Dialog>
  );
}
