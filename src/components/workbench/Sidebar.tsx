export function Sidebar() {
  return (
    <aside className="sidebar" aria-label="Project slaves">
      <div className="sidebar-title">Project</div>
      <button type="button" className="slave-item active" aria-current="true">
        TCP Slave - 127.0.0.1:1502
      </button>
      <button type="button" className="slave-item">
        RTU Slave - COM1
      </button>
    </aside>
  );
}
