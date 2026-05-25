export function ImportDialog() {
  return (
    <dialog className="import-dialog" aria-labelledby="import-dialog-title">
      <h2 id="import-dialog-title">Import registers</h2>
      <p>
        Select CSV or JSON, then map columns to address, value, format, access,
        and notes.
      </p>
      <button type="button">Choose file</button>
    </dialog>
  );
}
