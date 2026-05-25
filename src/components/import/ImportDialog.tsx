export function ImportDialog() {
  return (
    <dialog className="import-dialog">
      <h2>Import registers</h2>
      <p>
        Select CSV or JSON, then map columns to address, value, format, access,
        and notes.
      </p>
      <button type="button">Choose file</button>
    </dialog>
  );
}
