interface Props {
  name: string;
  /** What it means for the person. */
  about?: string;
  on: boolean;
  onSwitch: (on: boolean) => void;
}

export function Switch({ name, about, on, onSwitch }: Props) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={on}
      className="switch"
      onClick={() => onSwitch(!on)}
    >
      <span>
        {name}
        {about && <small>{about}</small>}
      </span>
      <i />
    </button>
  );
}
