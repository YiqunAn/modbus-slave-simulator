import type { SerialPortInfo } from "../../api/types";
import { messages, type Messages } from "../../i18n";

const commonBaudRates = [1200, 2400, 4800, 9600, 19200, 38400, 57600, 115200];

export type NewSlaveForm = {
  protocol: "tcp" | "rtu";
  name: string;
  unitId: number;
  tcpPort: number;
  portName: string;
  baudRate: number;
  parity: string;
  dataBits: number;
  stopBits: number;
};

type NewSlaveDialogProps = {
  form: NewSlaveForm;
  labels?: Messages["newSlave"];
  ports: SerialPortInfo[];
  isBusy: boolean;
  isTestingPort: boolean;
  onChange: (form: NewSlaveForm) => void;
  onClose: () => void;
  onRefreshPorts: () => void;
  onSubmit: () => void;
  onTestPort: () => void;
};

export function NewSlaveDialog({
  form,
  labels = messages.en.newSlave,
  ports,
  isBusy,
  isTestingPort,
  onChange,
  onClose,
  onRefreshPorts,
  onSubmit,
  onTestPort,
}: NewSlaveDialogProps) {
  const update = <K extends keyof NewSlaveForm>(
    key: K,
    value: NewSlaveForm[K],
  ) => onChange({ ...form, [key]: value });

  const selectProtocol = (protocol: NewSlaveForm["protocol"]) => {
    const nextName =
      protocol === "rtu" && form.name === "TCP Slave"
        ? "RTU Slave"
        : protocol === "tcp" && form.name === "RTU Slave"
          ? "TCP Slave"
          : form.name;

    onChange({ ...form, protocol, name: nextName });
  };

  const selectedDetectedPort = ports.some(
    (port) => port.portName === form.portName,
  )
    ? form.portName
    : "";
  const selectedPresetBaudRate = commonBaudRates.includes(form.baudRate)
    ? String(form.baudRate)
    : "custom";

  return (
    <div className="modal-backdrop">
      <section
        className="modal-panel"
        role="dialog"
        aria-modal="true"
          aria-labelledby="new-slave-dialog-title"
      >
        <div className="modal-header">
          <h2 id="new-slave-dialog-title">{labels.title}</h2>
          <button type="button" onClick={onClose}>
            {labels.close}
          </button>
        </div>

        <div className="segmented-control" aria-label={labels.transportType}>
          <button
            type="button"
            className={form.protocol === "tcp" ? "active" : ""}
            onClick={() => selectProtocol("tcp")}
          >
            TCP
          </button>
          <button
            type="button"
            className={form.protocol === "rtu" ? "active" : ""}
            onClick={() => selectProtocol("rtu")}
          >
            {labels.rtuSerial}
          </button>
        </div>

        <div className="form-grid">
          <label>
            {labels.name}
            <input
              value={form.name}
              onChange={(event) => update("name", event.currentTarget.value)}
            />
          </label>
          <label>
            {labels.unitId}
            <input
              min={1}
              max={247}
              type="number"
              value={form.unitId}
              onChange={(event) =>
                update("unitId", Number(event.currentTarget.value))
              }
            />
          </label>

          {form.protocol === "tcp" ? (
            <label>
              {labels.tcpPort}
              <input
                min={1}
                max={65535}
                type="number"
                value={form.tcpPort}
                onChange={(event) =>
                  update("tcpPort", Number(event.currentTarget.value))
                }
              />
            </label>
          ) : (
            <>
              <div className="field-stack">
                <label>
                  {labels.serialPort}
                  <select
                    aria-label={labels.detectedPorts}
                    value={selectedDetectedPort}
                    onChange={(event) =>
                      update("portName", event.currentTarget.value)
                    }
                  >
                    <option value="">{labels.selectDetectedPort}</option>
                    {ports.map((port) => (
                      <option key={port.portName} value={port.portName}>
                        {port.portName} - {port.portType}
                      </option>
                    ))}
                  </select>
                </label>
                <label>
                  {labels.manualSerialPort}
                  <input
                    placeholder="COM3"
                    value={form.portName}
                    onChange={(event) =>
                      update("portName", event.currentTarget.value)
                    }
                  />
                </label>
              </div>
              <div className="field-stack">
                <label>
                  {labels.baudRate}
                  <select
                    aria-label={labels.presetBaudRate}
                    value={selectedPresetBaudRate}
                    onChange={(event) => {
                      const value = event.currentTarget.value;
                      if (value !== "custom") {
                        update("baudRate", Number(value));
                      }
                    }}
                  >
                    <option value="custom">{labels.custom}</option>
                    {commonBaudRates.map((baudRate) => (
                      <option key={baudRate} value={baudRate}>
                        {baudRate}
                      </option>
                    ))}
                  </select>
                </label>
                <label>
                  {labels.customBaudRate}
                  <input
                    min={300}
                    type="number"
                    value={form.baudRate}
                    onChange={(event) =>
                      update("baudRate", Number(event.currentTarget.value))
                    }
                  />
                </label>
              </div>
              <label>
                {labels.parity}
                <select
                  value={form.parity}
                  onChange={(event) => update("parity", event.currentTarget.value)}
                >
                  <option value="None">{labels.none}</option>
                  <option value="Odd">{labels.odd}</option>
                  <option value="Even">{labels.even}</option>
                </select>
              </label>
              <label>
                {labels.dataBits}
                <select
                  value={form.dataBits}
                  onChange={(event) =>
                    update("dataBits", Number(event.currentTarget.value))
                  }
                >
                  <option value={7}>7</option>
                  <option value={8}>8</option>
                </select>
              </label>
              <label>
                {labels.stopBits}
                <select
                  value={form.stopBits}
                  onChange={(event) =>
                    update("stopBits", Number(event.currentTarget.value))
                  }
                >
                  <option value={1}>1</option>
                  <option value={2}>2</option>
                </select>
              </label>
              <div className="serial-actions">
                <button type="button" onClick={onRefreshPorts}>
                  {labels.refreshPorts}
                </button>
                <button
                  type="button"
                  disabled={isTestingPort}
                  onClick={onTestPort}
                >
                  {isTestingPort ? labels.testing : labels.testPort}
                </button>
              </div>
            </>
          )}
        </div>

        <div className="modal-footer">
          <button type="button" onClick={onClose}>
            {labels.cancel}
          </button>
          <button type="button" disabled={isBusy} onClick={onSubmit}>
            {isBusy ? labels.creating : labels.createSlave}
          </button>
        </div>
      </section>
    </div>
  );
}
