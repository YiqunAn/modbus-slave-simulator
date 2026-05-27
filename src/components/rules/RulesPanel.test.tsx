import { renderToStaticMarkup } from "react-dom/server";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { importRules, listRules } from "../../api/client";
import type { RuleSummary, SimulationRule } from "../../api/types";
import { messages } from "../../i18n";
import { RuleEditor } from "./RuleEditor";
import {
  editableRuleFromSummary,
  mergeRuleSummaries,
  RulesPanel,
  ruleLoadBelongsToSelectedSlave,
  ruleMutationBelongsToSelectedSlave,
  rulePayloadFromDraft,
  runRuleImportFlow,
} from "./RulesPanel";

vi.mock("../../api/client", () => ({
  deleteRule: vi.fn(),
  exportRules: vi.fn(),
  importRules: vi.fn(),
  listRules: vi.fn(),
  setRuleEnabled: vi.fn(),
  upsertRule: vi.fn(),
}));

vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: vi.fn(),
  save: vi.fn(),
}));

const importRulesMock = vi.mocked(importRules);
const listRulesMock = vi.mocked(listRules);

const formulaRule: SimulationRule = {
  id: "rule-formula",
  name: "Formula HR",
  enabled: true,
  kind: {
    type: "mapping",
    source: { area: "holdingRegisters", start: 10, quantity: 2 },
    target: { area: "inputRegisters", start: 20, quantity: 2 },
  },
  trigger: { type: "onRead" },
  matcher: {
    unitId: 7,
    functionCode: 4,
    area: "inputRegisters",
    start: 20,
    quantity: 2,
  },
  action: { type: "formula", expression: "source * 2 + timeMs" },
};

const faultRule: SimulationRule = {
  id: "rule-fault",
  name: "Delay reads",
  enabled: true,
  kind: { type: "fault" },
  trigger: { type: "onRequest" },
  matcher: {
    unitId: 1,
    functionCode: 3,
    area: "holdingRegisters",
    start: 0,
    quantity: 1,
  },
  action: { type: "fault", effect: { type: "delay", delayMs: 750 } },
};

beforeEach(() => {
  vi.clearAllMocks();
  listRulesMock.mockResolvedValue([]);
});

describe("RulesPanel edit helpers", () => {
  it("edits the full backend rule and preserves matcher plus formula action in the save payload", () => {
    const summary = ruleSummaryFor(formulaRule, "HR[10..11]", "IR[20..21]");

    const draft = editableRuleFromSummary(summary);
    const payload = rulePayloadFromDraft({ ...draft!, name: "  Formula HR  " });

    expect(draft).toEqual(formulaRule);
    expect(payload).toEqual({ ...formulaRule, name: "Formula HR" });
    expect(payload.matcher).toEqual(formulaRule.matcher);
    expect(payload.action).toEqual(formulaRule.action);
  });

  it("edits the full backend rule and preserves matcher plus fault effect in the save payload", () => {
    const summary = ruleSummaryFor(faultRule, null, null);

    const payload = rulePayloadFromDraft(editableRuleFromSummary(summary)!);

    expect(payload.matcher).toEqual(faultRule.matcher);
    expect(payload.action).toEqual(faultRule.action);
  });

  it("does not reconstruct persisted rules when the backend did not provide full rule data", () => {
    const summaryWithoutRule: RuleSummary = {
      id: formulaRule.id,
      name: formulaRule.name,
      enabled: formulaRule.enabled,
      kind: "mapping",
      trigger: "onRead",
      source: "HR[10..11]",
      target: "IR[20..21]",
    };

    expect(editableRuleFromSummary(summaryWithoutRule)).toBeUndefined();
  });

  it("rejects stale rule load results from a previously selected slave", () => {
    expect(ruleLoadBelongsToSelectedSlave("slave-a", "slave-a")).toBe(true);
    expect(ruleLoadBelongsToSelectedSlave("slave-a", "slave-b")).toBe(false);
    expect(ruleLoadBelongsToSelectedSlave("slave-a", undefined)).toBe(false);
  });

  it("rejects stale rule mutations from a previously selected slave", () => {
    expect(ruleMutationBelongsToSelectedSlave("slave-a", "slave-a")).toBe(true);
    expect(ruleMutationBelongsToSelectedSlave("slave-a", "slave-b")).toBe(false);
    expect(ruleMutationBelongsToSelectedSlave("slave-a", undefined)).toBe(false);
  });

  it("merges imported rule summaries without dropping existing rules", () => {
    const existing = ruleSummaryFor(formulaRule, "HR[10..11]", "IR[20..21]");
    const incoming = ruleSummaryFor({ ...faultRule, name: "Imported fault" }, null, null);

    expect(mergeRuleSummaries([existing], [incoming])).toEqual([existing, incoming]);
    expect(
      mergeRuleSummaries([existing], [{ ...existing, name: "Updated formula" }]),
    ).toEqual([{ ...existing, name: "Updated formula" }]);
  });
});

describe("RuleEditor", () => {
  it("offers onSlaveStart in the trigger selector", () => {
    const markup = renderToStaticMarkup(
      <RuleEditor
        dataAreaLabels={messages.en.dataAreas}
        isSaving={false}
        labels={messages.en.rules}
        rule={formulaRule}
        onCancel={() => undefined}
        onChange={() => undefined}
        onSave={() => undefined}
      />,
    );

    expect(markup).toContain('<option value="onSlaveStart">On start</option>');
  });

  it("does not offer slave-start or interval triggers for fault rules", () => {
    const markup = renderToStaticMarkup(
      <RuleEditor
        dataAreaLabels={messages.en.dataAreas}
        isSaving={false}
        labels={messages.en.rules}
        rule={faultRule}
        onCancel={() => undefined}
        onChange={() => undefined}
        onSave={() => undefined}
      />,
    );

    expect(markup).not.toContain('<option value="onSlaveStart">');
    expect(markup).not.toContain('<option value="intervalMs">');
    expect(markup).toContain('<option value="onRequest"');
    expect(markup).toContain(">Any request</option>");
    expect(markup).toContain('<option value="onRead">Read request</option>');
    expect(markup).toContain('<option value="onWrite">Write request</option>');
  });
});

describe("RulesPanel", () => {
  it("exposes JSON import and export commands in the toolbar", () => {
    const markup = renderToStaticMarkup(
      <RulesPanel
        dataAreaLabels={messages.en.dataAreas}
        isDesktopApiAvailable
        labels={messages.en.rules}
        selectedSlave={{
          id: "slave-1",
          name: "TCP Slave",
          unitId: 1,
          transport: "tcp",
          endpoint: "127.0.0.1:1502",
          status: "Stopped",
        }}
        onStatus={() => undefined}
      />,
    );

    expect(markup).toContain(">Import</button>");
    expect(markup).toContain(">Export</button>");
    expect(markup).toContain(">New rule</button>");
  });

  it("imports rules through the dialog flow and merges them into the list", async () => {
    const onStatus = vi.fn();
    const existing = ruleSummaryFor(formulaRule, "HR[10..11]", "IR[20..21]");
    const imported = ruleSummaryFor(
      { ...faultRule, name: "Imported fault" },
      null,
      null,
    );
    const merged: RuleSummary[][] = [];
    const refreshRules = vi.fn().mockResolvedValue(undefined);
    importRulesMock.mockResolvedValue([imported]);

    await runRuleImportFlow({
      getCurrentSlaveId: () => "slave-1",
      importRulesForSlave: importRulesMock,
      labels: messages.en.rules,
      mergeIntoRules: (incoming) =>
        merged.push(mergeRuleSummaries([existing], incoming)),
      onStatus,
      openRulesFile: async () => "E:\\bench\\rules.json",
      refreshRules,
      slaveId: "slave-1",
    });

    expect(merged).toEqual([[existing, imported]]);
    expect(onStatus).toHaveBeenCalledWith(
      "Imported 1 rule(s) from E:\\bench\\rules.json.",
    );
    expect(importRulesMock).toHaveBeenCalledWith(
      "slave-1",
      "E:\\bench\\rules.json",
    );
    expect(refreshRules).toHaveBeenCalledWith("slave-1");
  });

  it("does not import rules if the selected slave changed before import starts", async () => {
    const onStatus = vi.fn();
    const mergeIntoRules = vi.fn();
    const refreshRules = vi.fn().mockResolvedValue(undefined);

    await runRuleImportFlow({
      getCurrentSlaveId: () => "slave-2",
      importRulesForSlave: importRulesMock,
      labels: messages.en.rules,
      mergeIntoRules,
      onStatus,
      openRulesFile: async () => "E:\\bench\\rules.json",
      refreshRules,
      slaveId: "slave-1",
    });

    expect(importRulesMock).not.toHaveBeenCalled();
    expect(mergeIntoRules).not.toHaveBeenCalled();
    expect(onStatus).not.toHaveBeenCalled();
    expect(refreshRules).not.toHaveBeenCalled();
  });

  it("ignores imported rules if the selected slave changed before import returned", async () => {
    const onStatus = vi.fn();
    const imported = ruleSummaryFor(
      { ...faultRule, name: "Imported fault" },
      null,
      null,
    );
    const mergeIntoRules = vi.fn();
    const refreshRules = vi.fn().mockResolvedValue(undefined);
    let currentSlaveId = "slave-1";
    importRulesMock.mockImplementation(async () => {
      currentSlaveId = "slave-2";
      return [imported];
    });

    await runRuleImportFlow({
      getCurrentSlaveId: () => currentSlaveId,
      importRulesForSlave: importRulesMock,
      labels: messages.en.rules,
      mergeIntoRules,
      onStatus,
      openRulesFile: async () => "E:\\bench\\rules.json",
      refreshRules,
      slaveId: "slave-1",
    });

    expect(importRulesMock).toHaveBeenCalledWith(
      "slave-1",
      "E:\\bench\\rules.json",
    );
    expect(mergeIntoRules).not.toHaveBeenCalled();
    expect(onStatus).not.toHaveBeenCalled();
    expect(refreshRules).not.toHaveBeenCalled();
  });
});

function ruleSummaryFor(
  rule: SimulationRule,
  source: string | null,
  target: string | null,
): RuleSummary {
  return {
    id: rule.id,
    name: rule.name,
    enabled: rule.enabled,
    kind: rule.kind.type,
    trigger: rule.trigger.type,
    source,
    target,
    rule,
  };
}
