import type { DataAreaKey } from "../../api/types";
import { formatRegisterValue } from "../../domain/formatting";
import { messages, type Messages } from "../../i18n";

export type RegisterGridRow = {
  address: number;
  value: number;
  note?: string;
};

const sampleRows: RegisterGridRow[] = Array.from({ length: 64 }, (_, address) => ({
  address,
  value: address === 0 ? 4660 : 0,
  note: address === 0 ? "Sample value" : "",
}));

type RegisterGridProps = {
  area?: DataAreaKey;
  labels?: Messages["registerGrid"];
  rows?: RegisterGridRow[];
  onValueChange?: (address: number, value: number) => void;
};

function isBitArea(area: DataAreaKey) {
  return area === "coils" || area === "discreteInputs";
}

export function RegisterGrid({
  area = "holdingRegisters",
  labels = messages.en.registerGrid,
  rows = sampleRows,
  onValueChange,
}: RegisterGridProps) {
  const bitArea = isBitArea(area);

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
            <th scope="col">{labels.address}</th>
            <th scope="col">{labels.raw}</th>
            <th scope="col">{labels.value}</th>
            <th scope="col">{labels.note}</th>
          </tr>
        </thead>
        <tbody>
          {rows.map((row) => (
            <tr className="register-grid-row" key={row.address}>
              <td>{row.address}</td>
              <td>{row.value}</td>
              <td>
                {bitArea ? (
                  <label className="register-grid-boolean">
                    <input
                      type="checkbox"
                      checked={row.value !== 0}
                      readOnly={!onValueChange}
                      aria-label={`${labels.editValue} ${row.address}`}
                      onChange={(event) =>
                        onValueChange?.(
                          row.address,
                          event.currentTarget.checked ? 1 : 0,
                        )
                      }
                    />
                    <span>
                      {row.value !== 0 ? labels.trueValue : labels.falseValue}
                    </span>
                  </label>
                ) : (
                  <div className="register-grid-number">
                    <input
                      type="number"
                      min={0}
                      max={65535}
                      value={row.value}
                      readOnly={!onValueChange}
                      aria-label={`${labels.editValue} ${row.address}`}
                      onChange={(event) =>
                        onValueChange?.(
                          row.address,
                          Number(event.currentTarget.value),
                        )
                      }
                    />
                    <span>{formatRegisterValue([row.value], "hex")}</span>
                  </div>
                )}
              </td>
              <td>{row.note}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
