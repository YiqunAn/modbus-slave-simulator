import { describe, expect, it } from "vitest";
import type { SimulationRule } from "../../api/types";
import {
  applyActionToRule,
  createRuleDraft,
  normalizeRuleForKind,
} from "./ruleDefaults";

describe("rule defaults", () => {
  it("switches value rules to mapping rules when the selected action needs source data", () => {
    const valueRule = createRuleDraft("value");

    const copyRule = applyActionToRule(valueRule, "copy");
    const scaleRule = applyActionToRule(valueRule, "scaleOffset");

    expect(copyRule.kind).toEqual({
      type: "mapping",
      source: { area: "holdingRegisters", start: 0, quantity: 1 },
      target: valueRule.kind.type === "value" ? valueRule.kind.target : undefined,
    });
    expect(copyRule.action).toEqual({ type: "copy" });
    expect(scaleRule.kind.type).toBe("mapping");
    expect(scaleRule.action).toEqual({ type: "scaleOffset", scale: 1, offset: 0 });
  });

  it("preserves mapping source and target when changing between source-based actions", () => {
    const mappingRule: SimulationRule = {
      ...createRuleDraft("mapping"),
      kind: {
        type: "mapping",
        source: { area: "holdingRegisters", start: 10, quantity: 2 },
        target: { area: "inputRegisters", start: 20, quantity: 2 },
      },
    };

    const formulaRule = applyActionToRule(mappingRule, "formula");

    expect(formulaRule.kind).toEqual(mappingRule.kind);
    expect(formulaRule.action).toEqual({ type: "formula", expression: "source" });
  });

  it("resets source-based actions when converting a rule back to value type", () => {
    const mappingRule: SimulationRule = {
      ...createRuleDraft("mapping"),
      action: { type: "copy" },
    };

    const valueRule = normalizeRuleForKind(mappingRule, "value");

    expect(valueRule.kind.type).toBe("value");
    expect(valueRule.action).toEqual({ type: "fixed", value: 0 });
  });
});
