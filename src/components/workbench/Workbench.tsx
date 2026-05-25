import { RegisterGrid } from "../registers/RegisterGrid";
import { RegisterInspector } from "../registers/RegisterInspector";
import { TrafficLog } from "../logs/TrafficLog";
import { Sidebar } from "./Sidebar";
import { Toolbar } from "./Toolbar";

export function Workbench() {
  return (
    <main className="app-shell">
      <Toolbar />
      <div className="workbench">
        <Sidebar />
        <section className="main-pane" aria-label="Register workspace">
          <div className="tab-bar">
            <div className="tab-strip" role="tablist" aria-label="Open slaves">
              <button
                type="button"
                className="tab active"
                role="tab"
                id="slave-1-tab"
                aria-selected="true"
                aria-controls="slave-1-panel"
              >
                Slave 1
              </button>
            </div>
            <button
              type="button"
              className="tab tab-add"
              aria-label="Add slave"
            >
              +
            </button>
          </div>
          <div
            className="register-panel"
            role="tabpanel"
            id="slave-1-panel"
            aria-labelledby="slave-1-tab"
          >
            <RegisterGrid />
          </div>
        </section>
        <RegisterInspector />
      </div>
      <TrafficLog />
    </main>
  );
}
