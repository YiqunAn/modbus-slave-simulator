import type { Messages } from "../../i18n";

type SidebarSlave = {
  id: string;
  name: string;
  unitId: number;
  transport: "tcp" | "rtu";
  endpoint: string;
  status: "Stopped" | "Running";
};

type SidebarProps = {
  labels: Messages["sidebar"];
  selectedId?: string;
  slaves: SidebarSlave[];
  onSelect: (id: string) => void;
};

export function Sidebar({ labels, selectedId, slaves, onSelect }: SidebarProps) {
  return (
    <aside className="sidebar" aria-label={labels.ariaLabel}>
      <div className="sidebar-title">{labels.title}</div>
      {slaves.length === 0 ? (
        <p className="empty-state">{labels.empty}</p>
      ) : (
        slaves.map((slave) => (
          <button
            type="button"
            className={`slave-item ${slave.id === selectedId ? "active" : ""}`}
            aria-current={slave.id === selectedId ? "true" : undefined}
            key={slave.id}
            onClick={() => onSelect(slave.id)}
          >
            <span>{slave.name}</span>
            <small>
              {slave.transport.toUpperCase()} - {slave.endpoint} -{" "}
              {labels.status[slave.status]}
            </small>
          </button>
        ))
      )}
    </aside>
  );
}
