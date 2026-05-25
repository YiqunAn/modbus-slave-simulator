import { readFileSync } from "node:fs";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { Sidebar } from "./Sidebar";
import { Workbench } from "./Workbench";

describe("Workbench accessibility", () => {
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
    expect(markup).toContain("Sample value");
    expect(markup).toContain("0x1234");
    expect(markup).toContain("<h2>Inspector</h2>");
    expect(markup).toContain('<option value="binary"');
    expect(markup).toContain('<option value="one"');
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
  });
});
