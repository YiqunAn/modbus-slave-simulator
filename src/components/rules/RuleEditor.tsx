import type {
  AreaRange,
  DataAreaKey,
  FaultEffect,
  RequestMatcher,
  RuleAction,
  RuleKind,
  RuleTrigger,
  SimulationRule,
} from "../../api/types";
import type { Messages } from "../../i18n";
import {
  applyActionToRule,
  createFaultEffect,
  normalizeRuleForKind,
  updateRuleTrigger,
} from "./ruleDefaults";

type RuleEditorProps = {
  dataAreaLabels: Messages["dataAreas"];
  isSaving: boolean;
  labels: Messages["rules"];
  rule: SimulationRule;
  onCancel: () => void;
  onChange: (rule: SimulationRule) => void;
  onSave: () => void;
};

const dataTriggerTypes = [
  "onSlaveStart",
  "intervalMs",
  "onRead",
  "onWrite",
  "onRequest",
] as const;
const faultTriggerTypes = ["onRequest", "onRead", "onWrite"] as const;
const actionTypes = [
  "fixed",
  "randomInteger",
  "increment",
  "decrement",
  "toggle",
  "copy",
  "scaleOffset",
  "formula",
] as const;
const faultTypes = [
  "delay",
  "noResponse",
  "forceException",
  "disconnect",
  "corruptCrc",
] as const;

export function RuleEditor({
  dataAreaLabels,
  isSaving,
  labels,
  rule,
  onCancel,
  onChange,
  onSave,
}: RuleEditorProps) {
  const triggerTypes =
    rule.kind.type === "fault" ? faultTriggerTypes : dataTriggerTypes;
  const update = (patch: Partial<SimulationRule>) =>
    onChange({ ...rule, ...patch });
  const updateKind = (kind: RuleKind["type"]) =>
    onChange(normalizeRuleForKind(rule, kind));
  const updateTarget = (target: AreaRange) => {
    if (rule.kind.type === "fault") {
      return;
    }
    onChange({
      ...rule,
      kind: { ...rule.kind, target },
    });
  };
  const updateSource = (source: AreaRange) => {
    if (rule.kind.type !== "mapping") {
      return;
    }
    onChange({
      ...rule,
      kind: { ...rule.kind, source },
    });
  };
  const updateMatcher = (matcher: RequestMatcher) =>
    update({ matcher: cleanMatcher(matcher) });
  const updateFaultEffect = (effect: FaultEffect) => {
    update({ action: { type: "fault", effect } });
  };
  const faultEffect: FaultEffect =
    rule.action.type === "fault" ? rule.action.effect : { type: "noResponse" };

  return (
    <form
      className="rule-editor"
      onSubmit={(event) => {
        event.preventDefault();
        onSave();
      }}
    >
      <div className="rule-editor-header">
        <strong>{labels.editorTitle}</strong>
        <label className="inline-check">
          <input
            type="checkbox"
            checked={rule.enabled}
            onChange={(event) => update({ enabled: event.currentTarget.checked })}
          />
          {labels.enabled}
        </label>
      </div>

      <div className="rule-editor-grid">
        <label>
          {labels.name}
          <input
            value={rule.name}
            onChange={(event) => update({ name: event.currentTarget.value })}
          />
        </label>
        <label>
          {labels.type}
          <select
            value={rule.kind.type}
            onChange={(event) => updateKind(event.currentTarget.value as RuleKind["type"])}
          >
            <option value="value">{labels.typeLabels.value}</option>
            <option value="mapping">{labels.typeLabels.mapping}</option>
            <option value="fault">{labels.typeLabels.fault}</option>
          </select>
        </label>
        <label>
          {labels.trigger}
          <select
            value={rule.trigger.type}
            onChange={(event) =>
              update({
                trigger: updateRuleTrigger(
                  event.currentTarget.value as RuleTrigger["type"],
                  rule.trigger,
                ),
              })
            }
          >
            {triggerTypes.map((trigger) => (
              <option key={trigger} value={trigger}>
                {labels.triggerLabels[trigger]}
              </option>
            ))}
          </select>
        </label>
        {rule.trigger.type === "intervalMs" ? (
          <label>
            {labels.intervalMs}
            <input
              min={50}
              type="number"
              value={rule.trigger.intervalMs}
              onChange={(event) =>
                update({
                  trigger: {
                    type: "intervalMs",
                    intervalMs: Number(event.currentTarget.value),
                  },
                })
              }
            />
          </label>
        ) : null}
      </div>

      {rule.kind.type === "mapping" ? (
        <fieldset className="rule-fieldset">
          <legend>{labels.source}</legend>
          <RangeEditor
            dataAreaLabels={dataAreaLabels}
            labels={labels}
            range={rule.kind.source}
            onChange={updateSource}
          />
        </fieldset>
      ) : null}

      {rule.kind.type !== "fault" ? (
        <>
          <fieldset className="rule-fieldset">
            <legend>{labels.target}</legend>
            <RangeEditor
              dataAreaLabels={dataAreaLabels}
              labels={labels}
              range={rule.kind.target}
              onChange={updateTarget}
            />
          </fieldset>
          <fieldset className="rule-fieldset">
            <legend>{labels.action}</legend>
            <div className="rule-editor-grid">
              <label>
                {labels.action}
                <select
                  value={rule.action.type === "fault" ? "fixed" : rule.action.type}
                  onChange={(event) =>
                    onChange(
                      applyActionToRule(
                        rule,
                        event.currentTarget.value as RuleAction["type"],
                      ),
                    )
                  }
                >
                  {actionTypes.map((action) => (
                    <option key={action} value={action}>
                      {labels.actionLabels[action]}
                    </option>
                  ))}
                </select>
              </label>
              <ActionFields
                action={rule.action}
                labels={labels}
                onChange={(action) => update({ action })}
              />
            </div>
          </fieldset>
        </>
      ) : (
        <>
          <fieldset className="rule-fieldset">
            <legend>{labels.matcher}</legend>
            <div className="rule-editor-grid">
              <label>
                {labels.unitId}
                <input
                  min={1}
                  max={247}
                  placeholder="Any"
                  type="number"
                  value={rule.matcher.unitId ?? ""}
                  onChange={(event) =>
                    updateMatcher({
                      ...rule.matcher,
                      unitId: optionalNumber(event.currentTarget.value),
                    })
                  }
                />
              </label>
              <label>
                {labels.functionCode}
                <input
                  min={1}
                  max={127}
                  placeholder="03"
                  type="number"
                  value={rule.matcher.functionCode ?? ""}
                  onChange={(event) =>
                    updateMatcher({
                      ...rule.matcher,
                      functionCode: optionalNumber(event.currentTarget.value),
                    })
                  }
                />
              </label>
              <label>
                {labels.area}
                <select
                  value={rule.matcher.area ?? ""}
                  onChange={(event) =>
                    updateMatcher({
                      ...rule.matcher,
                      area:
                        event.currentTarget.value === ""
                          ? undefined
                          : (event.currentTarget.value as DataAreaKey),
                    })
                  }
                >
                  <option value="">{labels.any}</option>
                  {Object.entries(dataAreaLabels).map(([key, label]) => (
                    <option key={key} value={key}>
                      {label}
                    </option>
                  ))}
                </select>
              </label>
              <label>
                {labels.start}
                <input
                  min={0}
                  type="number"
                  value={rule.matcher.start ?? ""}
                  onChange={(event) =>
                    updateMatcher({
                      ...rule.matcher,
                      start: optionalNumber(event.currentTarget.value),
                    })
                  }
                />
              </label>
              <label>
                {labels.quantity}
                <input
                  min={1}
                  type="number"
                  value={rule.matcher.quantity ?? ""}
                  onChange={(event) =>
                    updateMatcher({
                      ...rule.matcher,
                      quantity: optionalNumber(event.currentTarget.value),
                    })
                  }
                />
              </label>
            </div>
          </fieldset>
          <fieldset className="rule-fieldset">
            <legend>{labels.faultEffect}</legend>
            <div className="rule-editor-grid">
              <label>
                {labels.faultEffect}
                <select
                  value={faultEffect.type}
                  onChange={(event) =>
                    updateFaultEffect(
                      createFaultEffect(
                        event.currentTarget.value as FaultEffect["type"],
                      ),
                    )
                  }
                >
                  {faultTypes.map((effect) => (
                    <option key={effect} value={effect}>
                      {labels.faultLabels[effect]}
                    </option>
                  ))}
                </select>
              </label>
              <FaultFields
                effect={faultEffect}
                labels={labels}
                onChange={updateFaultEffect}
              />
            </div>
          </fieldset>
        </>
      )}

      <div className="rule-editor-actions">
        <button type="button" onClick={onCancel}>
          {labels.cancel}
        </button>
        <button type="submit" disabled={isSaving || rule.name.trim() === ""}>
          {isSaving ? labels.saving : labels.save}
        </button>
      </div>
    </form>
  );
}

type RangeEditorProps = {
  dataAreaLabels: Messages["dataAreas"];
  labels: Messages["rules"];
  range: AreaRange;
  onChange: (range: AreaRange) => void;
};

function RangeEditor({
  dataAreaLabels,
  labels,
  range,
  onChange,
}: RangeEditorProps) {
  return (
    <div className="rule-editor-grid">
      <label>
        {labels.area}
        <select
          value={range.area}
          onChange={(event) =>
            onChange({ ...range, area: event.currentTarget.value as DataAreaKey })
          }
        >
          {Object.entries(dataAreaLabels).map(([key, label]) => (
            <option key={key} value={key}>
              {label}
            </option>
          ))}
        </select>
      </label>
      <label>
        {labels.start}
        <input
          min={0}
          max={65535}
          type="number"
          value={range.start}
          onChange={(event) =>
            onChange({ ...range, start: Number(event.currentTarget.value) })
          }
        />
      </label>
      <label>
        {labels.quantity}
        <input
          min={1}
          max={65536}
          type="number"
          value={range.quantity}
          onChange={(event) =>
            onChange({ ...range, quantity: Number(event.currentTarget.value) })
          }
        />
      </label>
    </div>
  );
}

type ActionFieldsProps = {
  action: RuleAction;
  labels: Messages["rules"];
  onChange: (action: RuleAction) => void;
};

function ActionFields({ action, labels, onChange }: ActionFieldsProps) {
  switch (action.type) {
    case "fixed":
      return (
        <label>
          {labels.value}
          <input
            type="number"
            value={action.value}
            onChange={(event) =>
              onChange({ ...action, value: Number(event.currentTarget.value) })
            }
          />
        </label>
      );
    case "randomInteger":
      return (
        <>
          <label>
            {labels.min}
            <input
              type="number"
              value={action.min}
              onChange={(event) =>
                onChange({ ...action, min: Number(event.currentTarget.value) })
              }
            />
          </label>
          <label>
            {labels.max}
            <input
              type="number"
              value={action.max}
              onChange={(event) =>
                onChange({ ...action, max: Number(event.currentTarget.value) })
              }
            />
          </label>
        </>
      );
    case "increment":
    case "decrement":
      return (
        <label>
          {labels.step}
          <input
            min={0}
            type="number"
            value={action.step}
            onChange={(event) =>
              onChange({ ...action, step: Number(event.currentTarget.value) })
            }
          />
        </label>
      );
    case "scaleOffset":
      return (
        <>
          <label>
            {labels.scale}
            <input
              step="0.1"
              type="number"
              value={action.scale}
              onChange={(event) =>
                onChange({ ...action, scale: Number(event.currentTarget.value) })
              }
            />
          </label>
          <label>
            {labels.offset}
            <input
              step="0.1"
              type="number"
              value={action.offset}
              onChange={(event) =>
                onChange({ ...action, offset: Number(event.currentTarget.value) })
              }
            />
          </label>
        </>
      );
    case "formula":
      return (
        <label className="wide-field">
          {labels.expression}
          <input
            value={action.expression}
            onChange={(event) =>
              onChange({ ...action, expression: event.currentTarget.value })
            }
          />
        </label>
      );
    default:
      return null;
  }
}

type FaultFieldsProps = {
  effect: FaultEffect;
  labels: Messages["rules"];
  onChange: (effect: FaultEffect) => void;
};

function FaultFields({ effect, labels, onChange }: FaultFieldsProps) {
  if (effect.type === "delay") {
    return (
      <label>
        {labels.delayMs}
        <input
          min={0}
          type="number"
          value={effect.delayMs}
          onChange={(event) =>
            onChange({ ...effect, delayMs: Number(event.currentTarget.value) })
          }
        />
      </label>
    );
  }

  if (effect.type === "forceException") {
    return (
      <label>
        {labels.exceptionCode}
        <input
          min={1}
          max={255}
          type="number"
          value={effect.exceptionCode}
          onChange={(event) =>
            onChange({
              ...effect,
              exceptionCode: Number(event.currentTarget.value),
            })
          }
        />
      </label>
    );
  }

  return null;
}

function optionalNumber(value: string) {
  return value === "" ? undefined : Number(value);
}

function cleanMatcher(matcher: RequestMatcher): RequestMatcher {
  return Object.fromEntries(
    Object.entries(matcher).filter(([, value]) => value !== undefined && value !== ""),
  ) as RequestMatcher;
}
