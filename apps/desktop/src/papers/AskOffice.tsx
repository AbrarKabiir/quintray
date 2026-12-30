import { Panel } from '../panel/Panel';
import type { Papers } from './usePapers';

/** Asked once, before Microsoft Office is used for the first time. See docs/adr/0017. */
export function AskOffice({ names, papers }: { names: string; papers: Papers }) {
  const { wanted, office, answer } = papers;
  const several = names.includes(' and ');
  const instead = wanted === 'to-pdf' && office?.libre;
  return (
    <Panel
      view="ask-office"
      title={`May Quintray use ${names}?`}
      intro={`${names} on this PC ${several ? 'do' : 'does'} this best.`}
      onClose={() => answer(false)}
      action={
        <>
          <button type="button" className="soft" onClick={() => answer(false)}>
            {instead ? 'Use LibreOffice' : 'Not now'}
          </button>
          <button type="button" className="main" onClick={() => answer(true)}>
            Yes, use {several ? 'them' : 'it'}
          </button>
        </>
      }
    >
      <ul className="plans">
        <li>Quintray itself never goes online.</li>
        <li>
          Microsoft Office may connect to Microsoft by itself, as it does when you open it. Quintray
          cannot see or stop that.
        </li>
        <li>It works on a copy, out of sight. Your own open documents are left alone.</li>
        <li>Quintray remembers a yes. You can take it back in the settings.</li>
      </ul>
    </Panel>
  );
}
