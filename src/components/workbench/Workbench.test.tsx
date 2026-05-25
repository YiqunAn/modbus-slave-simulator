import { readFileSync } from "node:fs";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { ImportDialog } from "../import/ImportDialog";
import { Sidebar } from "./Sidebar";
import { Workbench } from "./Workbench";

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
    expect(tablist).toContain('role="tab"');
    expect(tablist).toContain('aria-selected="true"');
    expect(tablist).not.toContain('aria-label="Add slave"');
  });

  it("renders the register grid in the active tab panel and inspector controls", () => {
    const markup = renderToStaticMarkup(<Workbench />);

    expect(markup).toContain('role="tabpanel"');
    expect(markup).toContain('id="slave-1-panel"');
    expect(markup).toContain('aria-labelledby="slave-1-tab"');
    expect(markup).toContain("<table");
    expect(markup).toContain("<thead");
    expect(markup).toContain("<tbody");
    expect(markup).toContain('<th scope="col">Address</th>');
    expect(markup).toContain("<td>0x1234</td>");
    expect(markup).toContain("Sample value");
    expect(markup).toContain(
      '<aside class="inspector-pane" aria-labelledby="register-inspector-heading">',
    );
    expect(markup).toContain(
      '<h2 id="register-inspector-heading">Inspector</h2>',
    );
    expect(markup).toContain('<option value="binary"');
    expect(markup).toContain('<option value="one"');
  });

  it("renders a filterable traffic log with sample row fields", () => {
    const markup = renderToStaticMarkup(<Workbench />);

    expect(markup).toContain('class="traffic-log"');
    expect(markup).toContain('class="traffic-log-toolbar"');
    expect(markup).toContain(">Traffic</strong>");
    expect(markup).toContain(
      'aria-label="Filter traffic by function, address, or status"',
    );
    expect(markup).toContain('class="traffic-log-table"');
    expect(markup).toContain("<table");
    expect(markup).toContain('<th scope="col">Time</th>');
    expect(markup).toContain('class="traffic-log-row"');
    expect(markup).toContain("<td>12:00:00.120</td>");
    expect(markup).toContain("<td>TCP Slave</td>");
    expect(markup).toContain("<td>1</td>");
    expect(markup).toContain("<td>03</td>");
    expect(markup).toContain("<td>OK</td>");
    expect(markup).toContain("<td>2 ms</td>");
  });

  it("exposes the active slave in the sidebar", () => {
    const markup = renderToStaticMarkup(<Sidebar />);

    expect(markup).toContain('aria-current="true"');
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
