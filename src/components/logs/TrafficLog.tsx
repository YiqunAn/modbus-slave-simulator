type TrafficRow = {
  id: string;
  at: string;
  slave: string;
  unitId: number;
  functionCode: string;
  status: "OK" | "Exception" | "Transport";
  elapsedMs: number;
};

const sampleRows: TrafficRow[] = [
  {
    id: "sample-1",
    at: "12:00:00.120",
    slave: "TCP Slave",
    unitId: 1,
    functionCode: "03",
    status: "OK",
    elapsedMs: 2,
  },
];

export function TrafficLog() {
  return (
    <section className="traffic-log" aria-label="Traffic log">
      <div className="traffic-log-toolbar">
        <strong>Traffic</strong>
        <input
          type="search"
          aria-label="Filter traffic by function, address, or status"
        />
      </div>
      <div className="traffic-log-table">
        <table>
          <thead>
            <tr>
              <th scope="col">Time</th>
              <th scope="col">Slave</th>
              <th scope="col">Unit</th>
              <th scope="col">Function</th>
              <th scope="col">Status</th>
              <th scope="col">Elapsed</th>
            </tr>
          </thead>
          <tbody>
            {sampleRows.map((row) => (
              <tr className="traffic-log-row" key={row.id}>
                <td>{row.at}</td>
                <td>{row.slave}</td>
                <td>{row.unitId}</td>
                <td>{row.functionCode}</td>
                <td>{row.status}</td>
                <td>{row.elapsedMs} ms</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </section>
  );
}
