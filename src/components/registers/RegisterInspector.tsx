import type { Messages } from "../../i18n";

type RegisterInspectorProps = {
  labels: Messages["inspector"];
};

export function RegisterInspector({ labels }: RegisterInspectorProps) {
  return (
    <aside
      className="inspector-pane"
      aria-labelledby="register-inspector-heading"
    >
      <h2 id="register-inspector-heading">{labels.heading}</h2>
      <label>
        {labels.format}
        <select defaultValue="hex">
          <option value="uint16">uint16</option>
          <option value="int16">int16</option>
          <option value="hex">hex</option>
          <option value="binary">binary</option>
        </select>
      </label>
      <label>
        {labels.addressBase}
        <select defaultValue="zero">
          <option value="zero">{labels.zeroBased}</option>
          <option value="one">{labels.oneBased}</option>
        </select>
      </label>
    </aside>
  );
}
