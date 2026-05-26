import type { Messages } from "../../i18n";

export type TrafficRow = {
  id: string;
  at: string;
  slave: string;
  unitId: number;
  functionCode: string;
  requestHex: string;
  responseHex: string;
  status: "OK" | "Exception" | "Transport";
  elapsedMs: number;
};

type TrafficLogProps = {
  labels: Messages["traffic"];
  logPath?: string;
  rows: TrafficRow[];
};

function frameText(value: string) {
  return value.trim() || "-";
}

export function TrafficLog({ labels, logPath, rows }: TrafficLogProps) {
  return (
    <section className="traffic-log" aria-label={labels.ariaLabel}>
      <div className="traffic-log-toolbar">
        <strong>{labels.title}</strong>
        <input
          type="search"
          aria-label={labels.filterLabel}
        />
        {logPath ? (
          <span className="traffic-log-path" title={logPath}>
            {labels.autoSave}: {logPath}
          </span>
        ) : null}
      </div>
      <div className="traffic-log-table">
        <table>
          <thead>
            <tr>
              <th scope="col">{labels.time}</th>
              <th scope="col">{labels.slave}</th>
              <th scope="col">{labels.unit}</th>
              <th scope="col">{labels.function}</th>
              <th scope="col">{labels.rx}</th>
              <th scope="col">{labels.tx}</th>
              <th scope="col">{labels.status}</th>
              <th scope="col">{labels.elapsed}</th>
            </tr>
          </thead>
          <tbody>
            {rows.length === 0 ? (
              <tr className="traffic-log-row">
                <td colSpan={8}>{labels.noTraffic}</td>
              </tr>
            ) : (
              rows.map((row) => (
                <tr className="traffic-log-row" key={row.id}>
                  <td>{row.at}</td>
                  <td>{row.slave}</td>
                  <td>{row.unitId}</td>
                  <td>{row.functionCode}</td>
                  <td>
                    <code className="traffic-frame" title={frameText(row.requestHex)}>
                      {frameText(row.requestHex)}
                    </code>
                  </td>
                  <td>
                    <code className="traffic-frame" title={frameText(row.responseHex)}>
                      {frameText(row.responseHex)}
                    </code>
                  </td>
                  <td>{labels.statusLabels[row.status]}</td>
                  <td>{row.elapsedMs} ms</td>
                </tr>
              ))
            )}
          </tbody>
        </table>
      </div>
    </section>
  );
}
