import { formatRegisterValue } from "../../domain/formatting";

const rows = Array.from({ length: 64 }, (_, address) => ({
  address,
  value: address === 0 ? 4660 : 0,
  note: address === 0 ? "Sample value" : "",
}));

export function RegisterGrid() {
  return (
    <div className="register-grid">
      <div className="register-grid-header">
        <span>Address</span>
        <span>Raw</span>
        <span>Value</span>
        <span>Note</span>
      </div>
      {rows.map((row) => (
        <div className="register-grid-row" key={row.address}>
          <span>{row.address}</span>
          <span>{row.value}</span>
          <span>{formatRegisterValue([row.value], "hex")}</span>
          <span>{row.note}</span>
        </div>
      ))}
    </div>
  );
}
