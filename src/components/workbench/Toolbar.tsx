import { FileInput, FolderOpen, Play, Plus, Save, Square } from "lucide-react";
import type { Language, Messages } from "../../i18n";

type ToolbarProps = {
  canControl: boolean;
  labels: Messages["toolbar"];
  language: Language;
  onLanguageChange: (language: Language) => void;
  onImport: () => void;
  onNewSlave: () => void;
  onOpenProject: () => void;
  onSaveProject: () => void;
  onStart: () => void;
  onStop: () => void;
};

export function Toolbar({
  canControl,
  labels,
  language,
  onLanguageChange,
  onImport,
  onNewSlave,
  onOpenProject,
  onSaveProject,
  onStart,
  onStop,
}: ToolbarProps) {
  return (
    <header className="toolbar" aria-label={labels.ariaLabel}>
      <button
        type="button"
        title={labels.newSlave}
        aria-label={labels.newSlave}
        onClick={onNewSlave}
      >
        <Plus size={18} strokeWidth={2} />
      </button>
      <button
        type="button"
        title={labels.openProject}
        aria-label={labels.openProject}
        onClick={onOpenProject}
      >
        <FolderOpen size={18} strokeWidth={2} />
      </button>
      <button
        type="button"
        title={labels.saveProject}
        aria-label={labels.saveProject}
        onClick={onSaveProject}
      >
        <Save size={18} strokeWidth={2} />
      </button>
      <button
        type="button"
        title={labels.importRegisters}
        aria-label={labels.importRegisters}
        onClick={onImport}
      >
        <FileInput size={18} strokeWidth={2} />
      </button>
      <span className="toolbar-divider" aria-hidden="true" />
      <button
        type="button"
        title={labels.start}
        aria-label={labels.start}
        disabled={!canControl}
        onClick={onStart}
      >
        <Play size={18} strokeWidth={2} />
      </button>
      <button
        type="button"
        title={labels.stop}
        aria-label={labels.stop}
        disabled={!canControl}
        onClick={onStop}
      >
        <Square size={18} strokeWidth={2} />
      </button>
      <span className="toolbar-spacer" aria-hidden="true" />
      <label className="language-switch">
        <span className="sr-only">{labels.language}</span>
        <select
          aria-label={labels.language}
          value={language}
          onChange={(event) =>
            onLanguageChange(event.currentTarget.value as Language)
          }
        >
          <option value="en">English</option>
          <option value="zh">中文</option>
        </select>
      </label>
    </header>
  );
}
