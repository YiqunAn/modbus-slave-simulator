import type {
  AreaRange,
  DataAreaKey,
  FaultEffect,
  RuleAction,
  RuleKind,
  RuleSummary,
  RuleTrigger,
  SimulationRule,
} from "../../api/types";

export const defaultAreaRange: AreaRange = {
  area: "holdingRegisters",
  start: 0,
  quantity: 1,
};

export function createRuleDraft(kind: RuleKind["type"] = "value"): SimulationRule {
  const id =
    typeof crypto !== "undefined" && "randomUUID" in crypto
      ? crypto.randomUUID()
      : `rule-${Date.now()}`;

  return normalizeRuleForKind(
    {
      id,
      name: "New rule",
      enabled: true,
      kind: { type: "value", target: { ...defaultAreaRange } },
      trigger: { type: "onRequest" },
      matcher: {},
      action: { type: "fixed", value: 0 },
    },
    kind,
  );
}

export function normalizeRuleForKind(
  rule: SimulationRule,
  kind: RuleKind["type"],
): SimulationRule {
  if (kind === "value") {
    return {
      ...rule,
      kind: {
        type: "value",
        target: getTargetRange(rule),
      },
      action: isFaultAction(rule.action) ? { type: "fixed", value: 0 } : rule.action,
    };
  }

  if (kind === "mapping") {
    return {
      ...rule,
      kind: {
        type: "mapping",
        source: getSourceRange(rule),
        target: getTargetRange(rule),
      },
      action: isFaultAction(rule.action) ? { type: "copy" } : rule.action,
    };
  }

  return {
    ...rule,
    kind: { type: "fault" },
    trigger:
      rule.trigger.type === "intervalMs" ? { type: "onRequest" } : rule.trigger,
    action: {
      type: "fault",
      effect: isFaultAction(rule.action)
        ? rule.action.effect
        : { type: "noResponse" },
    },
  };
}

export function updateRuleTrigger(
  triggerType: RuleTrigger["type"],
  current: RuleTrigger,
): RuleTrigger {
  if (triggerType === "intervalMs") {
    return {
      type: "intervalMs",
      intervalMs: current.type === "intervalMs" ? current.intervalMs : 1000,
    };
  }

  return { type: triggerType } as RuleTrigger;
}

export function createAction(actionType: RuleAction["type"]): RuleAction {
  switch (actionType) {
    case "fixed":
      return { type: "fixed", value: 0 };
    case "randomInteger":
      return { type: "randomInteger", min: 0, max: 100 };
    case "increment":
      return { type: "increment", step: 1 };
    case "decrement":
      return { type: "decrement", step: 1 };
    case "toggle":
      return { type: "toggle" };
    case "copy":
      return { type: "copy" };
    case "scaleOffset":
      return { type: "scaleOffset", scale: 1, offset: 0 };
    case "formula":
      return { type: "formula", expression: "source" };
    case "fault":
      return { type: "fault", effect: { type: "noResponse" } };
  }
}

export function createFaultEffect(effectType: FaultEffect["type"]): FaultEffect {
  switch (effectType) {
    case "delay":
      return { type: "delay", delayMs: 100 };
    case "noResponse":
      return { type: "noResponse" };
    case "forceException":
      return { type: "forceException", exceptionCode: 2 };
    case "disconnect":
      return { type: "disconnect" };
    case "corruptCrc":
      return { type: "corruptCrc" };
  }
}

export function ruleFromSummary(summary: RuleSummary): SimulationRule {
  const target = parseSummaryRange(summary.target) ?? { ...defaultAreaRange };
  const source = parseSummaryRange(summary.source) ?? { ...defaultAreaRange };

  return normalizeRuleForKind(
    {
      id: summary.id,
      name: summary.name,
      enabled: summary.enabled,
      kind:
        summary.kind === "mapping"
          ? { type: "mapping", source, target }
          : summary.kind === "fault"
            ? { type: "fault" }
            : { type: "value", target },
      trigger: parseSummaryTrigger(summary.trigger),
      matcher: {},
      action:
        summary.kind === "fault"
          ? { type: "fault", effect: { type: "noResponse" } }
          : summary.kind === "mapping"
            ? { type: "copy" }
            : { type: "fixed", value: 0 },
    },
    summary.kind,
  );
}

function getTargetRange(rule: SimulationRule): AreaRange {
  if (rule.kind.type === "fault") {
    return { ...defaultAreaRange };
  }

  return { ...rule.kind.target };
}

function getSourceRange(rule: SimulationRule): AreaRange {
  if (rule.kind.type === "mapping") {
    return { ...rule.kind.source };
  }

  return { ...defaultAreaRange };
}

function isFaultAction(action: RuleAction): action is Extract<RuleAction, { type: "fault" }> {
  return action.type === "fault";
}

function parseSummaryTrigger(trigger: string): RuleTrigger {
  if (trigger.startsWith("intervalMs:")) {
    return {
      type: "intervalMs",
      intervalMs: Number(trigger.split(":")[1]) || 1000,
    };
  }

  if (
    trigger === "onSlaveStart" ||
    trigger === "onRead" ||
    trigger === "onWrite" ||
    trigger === "onRequest"
  ) {
    return { type: trigger };
  }

  return { type: "onRequest" };
}

function parseSummaryRange(summary: string | null): AreaRange | undefined {
  const match = summary?.match(/^(CO|DI|IR|HR)\[(\d+)\.\.(\d+)\]$/);
  if (!match) {
    return undefined;
  }

  const areaByPrefix: Record<string, DataAreaKey> = {
    CO: "coils",
    DI: "discreteInputs",
    IR: "inputRegisters",
    HR: "holdingRegisters",
  };
  const start = Number(match[2]);
  const end = Number(match[3]);

  return {
    area: areaByPrefix[match[1]],
    start,
    quantity: Math.max(1, end - start + 1),
  };
}
