import { Component, lazy, memo, type ReactNode, Suspense, useEffect, useState } from 'react';
import type { HouseProps } from './House';
import { StillHouse } from './StillHouse';

// The controls come first. The house may arrive after them, never before.
const House = lazy(() => import('./House').then((file) => ({ default: memo(file.House) })));

/** False when there is no graphics driver that works, or when only the processor could do it. */
function canDraw(): boolean {
  const canvas = document.createElement('canvas');
  const gl = canvas.getContext('webgl2', { failIfMajorPerformanceCaveat: true });
  // The number of these is limited, so it is given back at once.
  gl?.getExtension('WEBGL_lose_context')?.loseContext();
  return gl !== null;
}

/** The house, or a picture of it when it cannot be drawn. Every feature stays either way. */
export function SafeHouse(props: Omit<HouseProps, 'onLost'>) {
  const [works, setWorks] = useState<boolean | null>(null);
  const [lost, setLost] = useState(false);
  useEffect(() => setWorks(canDraw()), []);

  if (works === null) return null;
  return (
    <div className={lost ? 'layers lost' : 'layers'}>
      {works && (
        <Boundary onError={() => setWorks(false)}>
          <Suspense>
            <House {...props} onLost={setLost} />
          </Suspense>
        </Boundary>
      )}
      {(lost || !works) && <StillHouse tool={props.tool} season={props.season} />}
    </div>
  );
}

/** An error in the scene ends the scene, not the app. */
class Boundary extends Component<{ onError: () => void; children: ReactNode }> {
  override state = { broken: false };
  static getDerivedStateFromError = () => ({ broken: true });
  override componentDidCatch() {
    this.props.onError();
  }
  override render() {
    return this.state.broken ? null : this.props.children;
  }
}
