export function RegisterInspector() {
  return (
    <aside className="inspector-pane">
      <h2>Inspector</h2>
      <label>
        Format
        <select defaultValue="hex">
          <option value="uint16">uint16</option>
          <option value="int16">int16</option>
          <option value="hex">hex</option>
          <option value="binary">binary</option>
        </select>
      </label>
      <label>
        Address base
        <select defaultValue="zero">
          <option value="zero">0-based</option>
          <option value="one">1-based</option>
        </select>
      </label>
    </aside>
  );
}
