import { Dialog } from './Dialog';
import type { Asked } from './useClosing';

/** The person wants to close the window while files are converted. The safe answer comes first. */
export function Closing({ asked }: { asked: Asked }) {
  const { jobs, onlyFiles, ready, keep, stop } = asked;
  const what = onlyFiles
    ? `${jobs} ${jobs === 1 ? 'file is' : 'files are'} still converting`
    : `${jobs} ${jobs === 1 ? 'job is' : 'jobs are'} still running`;
  const question = `${what}. Stop ${jobs === 1 ? 'it' : 'them'}?`;
  const safe = onlyFiles && jobs === 1 ? 'Your original is safe.' : 'Your originals are safe.';
  return (
    <Dialog className="closing" label={question} onClose={keep}>
      <h2>{question}</h2>
      <p>{ready ? `What is ready stays. ${safe}` : safe}</p>
      <div>
        <button type="button" className="main" onClick={keep}>
          {onlyFiles ? 'Keep converting' : 'Keep working'}
        </button>
        <button type="button" className="soft" onClick={stop}>
          Stop and close
        </button>
      </div>
    </Dialog>
  );
}
