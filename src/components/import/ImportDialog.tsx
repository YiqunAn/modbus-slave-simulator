import { messages, type Messages } from "../../i18n";

type ImportDialogProps = {
  labels?: Messages["importDialog"];
  open?: boolean;
  onClose?: () => void;
};

export function ImportDialog({
  labels = messages.en.importDialog,
  open = true,
  onClose,
}: ImportDialogProps) {
  if (!open) {
    return null;
  }

  return (
    <dialog
      className="import-dialog"
      aria-labelledby="import-dialog-title"
      open
    >
      <h2 id="import-dialog-title">{labels.title}</h2>
      <p>{labels.description}</p>
      <button type="button">{labels.chooseFile}</button>
      <button type="button" onClick={onClose}>
        {labels.close}
      </button>
    </dialog>
  );
}
