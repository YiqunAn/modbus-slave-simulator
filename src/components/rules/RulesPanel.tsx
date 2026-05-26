import { Pencil, Plus, Trash2 } from "lucide-react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  deleteRule,
  listRules,
  setRuleEnabled,
  upsertRule,
} from "../../api/client";
import type { RuleSummary, SimulationRule, SlaveSummary } from "../../api/types";
import type { Messages } from "../../i18n";
import { RuleEditor } from "./RuleEditor";
import { createRuleDraft } from "./ruleDefaults";

type RulesPanelProps = {
  dataAreaLabels: Messages["dataAreas"];
  isDesktopApiAvailable: boolean;
  labels: Messages["rules"];
  selectedSlave?: SlaveSummary;
  onStatus: (message: string) => void;
};

export function RulesPanel({
  dataAreaLabels,
  isDesktopApiAvailable,
  labels,
  selectedSlave,
  onStatus,
}: RulesPanelProps) {
  const [rules, setRules] = useState<RuleSummary[]>([]);
  const [draft, setDraft] = useState<SimulationRule>();
  const [isLoading, setIsLoading] = useState(false);
  const [isSaving, setIsSaving] = useState(false);
  const canUseRules = Boolean(selectedSlave && isDesktopApiAvailable);
  const selectedSlaveId = selectedSlave?.id;
  const selectedSlaveIdRef = useRef<string | undefined>(selectedSlaveId);

  useEffect(() => {
    selectedSlaveIdRef.current = selectedSlaveId;
  }, [selectedSlaveId]);

  const ruleCountLabel = useMemo(
    () => labels.ruleCount(rules.length),
    [labels, rules.length],
  );

  const refreshRules = useCallback(async (slaveId = selectedSlaveId) => {
    if (!slaveId || !isDesktopApiAvailable) {
      setRules([]);
      setIsLoading(false);
      return;
    }

    setIsLoading(true);
    try {
      const nextRules = await listRules(slaveId);
      if (ruleLoadBelongsToSelectedSlave(slaveId, selectedSlaveIdRef.current)) {
        setRules(nextRules);
      }
    } catch (error) {
      if (ruleLoadBelongsToSelectedSlave(slaveId, selectedSlaveIdRef.current)) {
        onStatus(labels.loadFailed(String(error)));
      }
    } finally {
      if (ruleLoadBelongsToSelectedSlave(slaveId, selectedSlaveIdRef.current)) {
        setIsLoading(false);
      }
    }
  }, [isDesktopApiAvailable, labels, onStatus, selectedSlaveId]);

  useEffect(() => {
    setDraft(undefined);
  }, [selectedSlaveId]);

  useEffect(() => {
    void refreshRules(selectedSlaveId);
  }, [refreshRules, selectedSlaveId]);

  const createNewRule = () => {
    setDraft(createRuleDraft("value"));
  };

  const editRule = (summary: RuleSummary) => {
    const editableRule = editableRuleFromSummary(summary);
    if (editableRule) {
      setDraft(editableRule);
    }
  };

  const toggleRule = async (summary: RuleSummary, enabled: boolean) => {
    if (!selectedSlave) {
      return;
    }

    try {
      const updated = await setRuleEnabled(selectedSlave.id, summary.id, enabled);
      setRules((current) =>
        current.map((rule) => (rule.id === updated.id ? updated : rule)),
      );
      onStatus(labels.savedStatus(updated.name));
    } catch (error) {
      onStatus(labels.saveFailed(String(error)));
    }
  };

  const removeRule = async (summary: RuleSummary) => {
    if (!selectedSlave) {
      return;
    }

    try {
      await deleteRule(selectedSlave.id, summary.id);
      setRules((current) => current.filter((rule) => rule.id !== summary.id));
      if (draft?.id === summary.id) {
        setDraft(undefined);
      }
      onStatus(labels.deletedStatus(summary.name));
    } catch (error) {
      onStatus(labels.deleteFailed(String(error)));
    }
  };

  const saveDraft = async () => {
    if (!selectedSlave || !draft) {
      return;
    }

    setIsSaving(true);
    try {
      const cleanedDraft = rulePayloadFromDraft(draft);
      const summary = await upsertRule(selectedSlave.id, cleanedDraft);
      setRules((current) => {
        const exists = current.some((rule) => rule.id === summary.id);
        return exists
          ? current.map((rule) => (rule.id === summary.id ? summary : rule))
          : [summary, ...current];
      });
      setDraft(undefined);
      onStatus(labels.savedStatus(summary.name));
      void refreshRules(selectedSlave.id);
    } catch (error) {
      onStatus(labels.saveFailed(String(error)));
    } finally {
      setIsSaving(false);
    }
  };

  if (!selectedSlave) {
    return (
      <div className="rules-panel">
        <div className="empty-workspace">{labels.noSlave}</div>
      </div>
    );
  }

  if (!isDesktopApiAvailable) {
    return (
      <div className="rules-panel">
        <div className="rules-toolbar">
          <strong>{labels.title}</strong>
          <span>{labels.previewDisabled}</span>
        </div>
        <div className="empty-workspace">{labels.previewDisabled}</div>
      </div>
    );
  }

  return (
    <div className="rules-panel">
      <div className="rules-toolbar">
        <strong>{labels.title}</strong>
        <span>{isLoading ? labels.loading : ruleCountLabel}</span>
        <button type="button" disabled={!canUseRules} onClick={createNewRule}>
          <Plus size={15} strokeWidth={2} />
          {labels.newRule}
        </button>
      </div>

      <div className="rules-content">
        <div className="rules-list" aria-label={labels.listAriaLabel}>
          <table className="rules-table">
            <thead>
              <tr>
                <th scope="col">{labels.enabledShort}</th>
                <th scope="col">{labels.name}</th>
                <th scope="col">{labels.type}</th>
                <th scope="col">{labels.trigger}</th>
                <th scope="col">{labels.summary}</th>
                <th scope="col">{labels.actions}</th>
              </tr>
            </thead>
            <tbody>
              {rules.length === 0 ? (
                <tr>
                  <td colSpan={6}>{labels.empty}</td>
                </tr>
              ) : (
                rules.map((rule) => (
                  <tr key={rule.id}>
                    <td>
                      <input
                        aria-label={labels.toggleRule(rule.name)}
                        checked={rule.enabled}
                        type="checkbox"
                        onChange={(event) =>
                          void toggleRule(rule, event.currentTarget.checked)
                        }
                      />
                    </td>
                    <td>
                      <strong>{rule.name}</strong>
                    </td>
                    <td>
                      <span className={`rule-badge ${rule.kind}`}>
                        {labels.typeLabels[rule.kind]}
                      </span>
                    </td>
                    <td>{formatTrigger(rule.trigger, labels)}</td>
                    <td>{formatRuleSummary(rule, labels)}</td>
                    <td>
                      <div className="rule-row-actions">
                        <button
                          type="button"
                          disabled={!rule.rule}
                          title={labels.edit}
                          aria-label={labels.edit}
                          onClick={() => editRule(rule)}
                        >
                          <Pencil size={14} strokeWidth={2} />
                        </button>
                        <button
                          type="button"
                          title={labels.delete}
                          aria-label={labels.delete}
                          onClick={() => void removeRule(rule)}
                        >
                          <Trash2 size={14} strokeWidth={2} />
                        </button>
                      </div>
                    </td>
                  </tr>
                ))
              )}
            </tbody>
          </table>
        </div>

        {draft ? (
          <RuleEditor
            dataAreaLabels={dataAreaLabels}
            isSaving={isSaving}
            labels={labels}
            rule={draft}
            onCancel={() => setDraft(undefined)}
            onChange={setDraft}
            onSave={() => void saveDraft()}
          />
        ) : (
          <div className="rules-editor-placeholder">{labels.selectRule}</div>
        )}
      </div>
    </div>
  );
}

export function editableRuleFromSummary(
  summary: RuleSummary,
): SimulationRule | undefined {
  return summary.rule;
}

export function ruleLoadBelongsToSelectedSlave(
  requestedSlaveId: string,
  currentSlaveId: string | undefined,
) {
  return requestedSlaveId === currentSlaveId;
}

export function rulePayloadFromDraft(draft: SimulationRule): SimulationRule {
  return { ...draft, name: draft.name.trim() };
}

function formatRuleSummary(rule: RuleSummary, labels: Messages["rules"]) {
  if (rule.kind === "mapping") {
    return `${rule.source ?? labels.any} -> ${rule.target ?? labels.any}`;
  }

  if (rule.kind === "value") {
    return rule.target ?? labels.any;
  }

  return labels.faultSummary;
}

function formatTrigger(trigger: string, labels: Messages["rules"]) {
  if (trigger.startsWith("intervalMs:")) {
    return labels.everyMs(Number(trigger.split(":")[1]) || 0);
  }

  if (
    trigger === "onRead" ||
    trigger === "onWrite" ||
    trigger === "onRequest" ||
    trigger === "onSlaveStart"
  ) {
    return labels.triggerLabels[trigger];
  }

  return trigger;
}
