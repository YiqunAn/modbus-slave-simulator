import { FileInput, FolderOpen, Play, Plus, Save, Square } from "lucide-react";

export function Toolbar() {
  return (
    <header className="toolbar" aria-label="Workbench toolbar">
      <button type="button" title="New slave" aria-label="New slave">
        <Plus size={18} strokeWidth={2} />
      </button>
      <button type="button" title="Open project" aria-label="Open project">
        <FolderOpen size={18} strokeWidth={2} />
      </button>
      <button type="button" title="Save project" aria-label="Save project">
        <Save size={18} strokeWidth={2} />
      </button>
      <button
        type="button"
        title="Import registers"
        aria-label="Import registers"
      >
        <FileInput size={18} strokeWidth={2} />
      </button>
      <span className="toolbar-divider" aria-hidden="true" />
      <button
        type="button"
        title="Start selected slave"
        aria-label="Start selected slave"
      >
        <Play size={18} strokeWidth={2} />
      </button>
      <button
        type="button"
        title="Stop selected slave"
        aria-label="Stop selected slave"
      >
        <Square size={18} strokeWidth={2} />
      </button>
    </header>
  );
}
