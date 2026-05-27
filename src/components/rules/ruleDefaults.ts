import type {
  AreaRange,
  FaultEffect,
  RuleAction,
  RuleKind,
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
      action:
        isFaultAction(rule.action) || actionNeedsSource(rule.action)
          ? { type: "fixed", value: 0 }
          : rule.action,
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
    trigger: isFaultTrigger(rule.trigger) ? rule.trigger : { type: "onRequest" },
    action: {
      type: "fault",
      effect: isFaultAction(rule.action)
        ? rule.action.effect
        : { type: "noResponse" },
    },
  };
}

export function applyActionToRule(
  rule: SimulationRule,
  actionType: RuleAction["type"],
): SimulationRule {
  const action = createAction(actionType);
  if (actionNeedsSource(action)) {
    return {
      ...normalizeRuleForKind(rule, "mapping"),
      action,
    };
  }

  return {
    ...rule,
    action,
  };
}

function actionNeedsSource(action: RuleAction) {
  return (
    action.type === "copy" ||
    action.type === "scaleOffset" ||
    action.type === "formula"
  );
}

function isFaultTrigger(trigger: RuleTrigger): boolean {
  return (
    trigger.type === "onRequest" ||
    trigger.type === "onRead" ||
    trigger.type === "onWrite"
  );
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
