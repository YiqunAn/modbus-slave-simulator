import { formatRegisterValue } from "../../domain/formatting";

const rows = Array.from({ length: 64 }, (_, address) => ({
  address,
  value: address === 0 ? 4660 : 0,
  note: address === 0 ? "Sample value" : "",
}));

export function RegisterGrid() {
  return (
    <div className="register-grid">
      <table className="register-grid-table">
        <colgroup>
          <col className="register-grid-address" />
          <col className="register-grid-raw" />
          <col className="register-grid-value" />
          <col className="register-grid-note" />
        </colgroup>
        <thead>
          <tr className="register-grid-header">
            <th scope="col">Address</th>
            <th scope="col">Raw</th>
            <th scope="col">Value</th>
            <th scope="col">Note</th>
          </tr>
        </thead>
        <tbody>
          {rows.map((row) => (
            <tr className="register-grid-row" key={row.address}>
              <td>{row.address}</td>
              <td>{row.value}</td>
              <td>{formatRegisterValue([row.value], "hex")}</td>
              <td>{row.note}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
