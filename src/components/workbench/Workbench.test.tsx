import { readFileSync } from "node:fs";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { detectInitialLanguage, messages } from "../../i18n";
import { ImportDialog } from "../import/ImportDialog";
import { TrafficLog } from "../logs/TrafficLog";
import { RegisterGrid } from "../registers/RegisterGrid";
import { NewSlaveDialog, type NewSlaveForm } from "./NewSlaveDialog";
import { Sidebar } from "./Sidebar";
import { Workbench } from "./Workbench";

const newSlaveForm: NewSlaveForm = {
  protocol: "rtu",
  name: "RTU Slave",
  unitId: 1,
  tcpPort: 1502,
  portName: "COM3",
  baudRate: 9600,
  parity: "None",
  dataBits: 8,
  stopBits: 1,
};

const activeMessages = messages[detectInitialLanguage()];

describe("Workbench accessibility", () => {
  it("names the import dialog from its visible heading", () => {
    const markup = renderToStaticMarkup(<ImportDialog />);

    expect(markup).toContain('aria-labelledby="import-dialog-title"');
    expect(markup).toContain('<h2 id="import-dialog-title">Import registers</h2>');
  });

  it("keeps the add command outside the tablist and marks the active tab", () => {
    const markup = renderToStaticMarkup(<Workbench />);
    const tablist = markup.match(
      /<div class="tab-strip" role="tablist"[\s\S]*?<\/div>/,
    )?.[0];

    expect(tablist).toBeDefined();
    expect(tablist).not.toContain(
      `aria-label="${activeMessages.workbench.addSlave}"`,
    );
    expect(markup).toContain(
      `aria-label="${activeMessages.workbench.addSlave}"`,
    );
  });

  it("renders the register grid in the active tab panel and inspector controls", () => {
    const markup = renderToStaticMarkup(<Workbench />);

    expect(markup).toContain('role="tabpanel"');
    expect(markup).toContain('id="slave-1-panel"');
    expect(markup).toContain('aria-labelledby="slave-1-tab"');
    expect(markup).toContain(activeMessages.workbench.emptyWorkspace);
    expect(markup).toContain(
      '<aside class="inspector-pane" aria-labelledby="register-inspector-heading">',
    );
    expect(markup).toContain(
      `<h2 id="register-inspector-heading">${activeMessages.inspector.heading}</h2>`,
    );
    expect(markup).toContain('<option value="binary"');
    expect(markup).toContain('<option value="one"');
  });

  it("offers all Modbus data areas and a language selector", () => {
    const markup = renderToStaticMarkup(<Workbench />);

    expect(markup).toContain(`aria-label="${activeMessages.toolbar.language}"`);
    expect(markup).toContain(activeMessages.dataAreas.coils);
    expect(markup).toContain(activeMessages.dataAreas.discreteInputs);
    expect(markup).toContain(activeMessages.dataAreas.inputRegisters);
    expect(markup).toContain(activeMessages.dataAreas.holdingRegisters);
    expect(markup).toContain("English");
    expect(markup).toContain("中文");
  });

  it("starts on registers and exposes a compact rules workspace switch", () => {
    const markup = renderToStaticMarkup(<Workbench />);

    expect(markup).toContain(
      `aria-label="${activeMessages.workbench.workspaceView}"`,
    );
    expect(markup).toContain(
      `aria-selected="true">${activeMessages.workbench.registersView}</button>`,
    );
    expect(markup).toContain(
      `aria-selected="false">${activeMessages.workbench.rulesView}</button>`,
    );
    expect(markup).toContain(activeMessages.workbench.emptyWorkspace);
  });

  it("renders editable controls for bit and register data areas", () => {
    const coilMarkup = renderToStaticMarkup(
      <RegisterGrid
        area="coils"
        rows={[{ address: 0, value: 1 }]}
        labels={messages.en.registerGrid}
        onValueChange={() => undefined}
      />,
    );
    const registerMarkup = renderToStaticMarkup(
      <RegisterGrid
        area="holdingRegisters"
        rows={[{ address: 0, value: 4660 }]}
        labels={messages.en.registerGrid}
        onValueChange={() => undefined}
      />,
    );

    expect(coilMarkup).toContain('type="checkbox"');
    expect(coilMarkup).toContain("True");
    expect(registerMarkup).toContain('type="number"');
    expect(registerMarkup).toContain("0x1234");
  });

  it("renders a filterable traffic log with sample row fields", () => {
    const markup = renderToStaticMarkup(<Workbench />);

    expect(markup).toContain('class="traffic-log"');
    expect(markup).toContain('class="traffic-log-toolbar"');
    expect(markup).toContain(`>${activeMessages.traffic.title}</strong>`);
    expect(markup).toContain(
      `aria-label="${activeMessages.traffic.filterLabel}"`,
    );
    expect(markup).toContain('class="traffic-log-table"');
    expect(markup).toContain("<table");
    expect(markup).toContain(`<th scope="col">${activeMessages.traffic.time}</th>`);
    expect(markup).toContain('class="traffic-log-row"');
    expect(markup).toContain(activeMessages.traffic.noTraffic);
  });

  it("renders raw request and response frames in the traffic log", () => {
    const markup = renderToStaticMarkup(
      <TrafficLog
        labels={messages.en.traffic}
        logPath="C:\\Users\\ASUS\\AppData\\Local\\Modbus Slave Simulator\\logs\\traffic-2026-05-26.jsonl"
        rows={[
          {
            id: "traffic-1",
            at: "12:00:00",
            slave: "RTU Slave",
            unitId: 1,
            functionCode: "0x10 Write Multiple Registers",
            requestHex: "01 10 00 00 00 02 04 00 01 00 02",
            responseHex: "01 10 00 00 00 02",
            status: "OK",
            elapsedMs: 3,
          },
        ]}
      />,
    );

    expect(markup).toContain("<th scope=\"col\">RX</th>");
    expect(markup).toContain("<th scope=\"col\">TX</th>");
    expect(markup).toContain("01 10 00 00 00 02 04 00 01 00 02");
    expect(markup).toContain("traffic-2026-05-26.jsonl");
  });

  it("exposes the active slave in the sidebar", () => {
    const markup = renderToStaticMarkup(
      <Sidebar
        labels={messages.en.sidebar}
        selectedId="slave-1"
        slaves={[
          {
            id: "slave-1",
            name: "TCP Slave",
            unitId: 1,
            transport: "tcp",
            endpoint: "127.0.0.1:1502",
            status: "Stopped",
          },
        ]}
        onSelect={() => undefined}
      />,
    );

    expect(markup).toContain('aria-current="true"');
    expect(markup).toContain("127.0.0.1:1502");
  });

  it("renders RTU serial controls in the new slave dialog", () => {
    const markup = renderToStaticMarkup(
      <NewSlaveDialog
        form={newSlaveForm}
        ports={[
          { portName: "COM3", portType: "USB" },
          { portName: "COM4", portType: "Bluetooth" },
        ]}
        isBusy={false}
        isTestingPort={false}
        onChange={() => undefined}
        onClose={() => undefined}
        onRefreshPorts={() => undefined}
        onSubmit={() => undefined}
        onTestPort={() => undefined}
      />,
    );

    expect(markup).toContain("RTU / Serial");
    expect(markup).toContain("Serial port");
    expect(markup).toContain('aria-label="Detected serial ports"');
    expect(markup).toContain("Manual serial port");
    expect(markup).toContain("COM3");
    expect(markup).toContain("COM4");
    expect(markup).toContain("Baud rate");
    expect(markup).toContain('aria-label="Preset baud rate"');
    expect(markup).toContain("Custom baud rate");
    expect(markup).toContain('<option value="9600"');
    expect(markup).toContain('<option value="115200"');
    expect(markup).toContain("Refresh ports");
    expect(markup).toContain("Test port");
  });
});

describe("Workbench responsive layout", () => {
  it("stacks the workbench panes on narrow viewports", () => {
    const styles = readFileSync(
      new URL("../../styles.css", import.meta.url),
      "utf8",
    );

    expect(styles).toContain("@media (max-width: 760px)");
    expect(styles).toContain("overflow-y: auto");
    expect(styles).toContain("grid-template-columns: minmax(0, 1fr)");
    expect(styles).toContain("grid-template-rows: auto minmax(320px, 1fr) auto");
    expect(styles).toContain("height: min(460px, 60vh)");
  });
});
