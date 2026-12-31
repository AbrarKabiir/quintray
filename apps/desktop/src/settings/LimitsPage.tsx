import { useEffect } from 'react';
import type { Core, Settings } from '../core/core';
import { Panel } from '../panel/Panel';
import type { LimitList } from '../share/useLimits';
import { NamePattern } from './NamePattern';
import { PlaceList } from './PlaceList';

interface Props {
  core: Core;
  list: LimitList;
  assignment: Settings['assignment'];
  onAssignment: (assignment: Settings['assignment']) => void;
  /** Where the person came from: "Share", or "the settings". */
  back: string;
  onBack: () => void;
}

/** What each place takes, and how an assignment is named. */
export function LimitsPage({ core, list, assignment, onAssignment, back, onBack }: Props) {
  const { limits, load } = list;
  useEffect(load, [load]);
  return (
    <Panel
      view="limits"
      title="Limits and names"
      intro="Apps and universities change their rules. Write down what is true for you."
      onClose={onBack}
      action={
        <button type="button" className="main" onClick={onBack}>
          Back to {back}
        </button>
      }
    >
      <h3>What each place takes</h3>
      {limits.length > 0 && <PlaceList list={list} />}
      <NamePattern {...{ core, assignment, onAssignment }} />
    </Panel>
  );
}
