import { useCallback, useEffect, useMemo, useState } from "react";
import { open as openFileDialog, save as saveFileDialog } from "@tauri-apps/plugin-dialog";
import {
  createRtuSlave,
  createTcpSlave,
  getTrafficLogInfo,
  listTrafficEvents,
  listSerialPorts,
  listSlaves,
  openProject,
  readDataArea,
  saveProject,
  startSlave,
  stopSlave,
  testRtuPort,
  writeDataValue,
} from "../../api/client";
import type { DataAreaKey, SerialPortInfo, SlaveSummary } from "../../api/types";
import {
  dataAreaKeys,
  detectInitialLanguage,
  messages,
  type Language,
} from "../../i18n";
import { ImportDialog } from "../import/ImportDialog";
import { RegisterGrid, type RegisterGridRow } from "../registers/RegisterGrid";
import { RegisterInspector } from "../registers/RegisterInspector";
import { TrafficLog, type TrafficRow } from "../logs/TrafficLog";
import { NewSlaveDialog, type NewSlaveForm } from "./NewSlaveDialog";
import { RulesPanel } from "../rules/RulesPanel";
import { Sidebar } from "./Sidebar";
import { Toolbar } from "./Toolbar";

type UiSlave = SlaveSummary & {
  status: "Stopped" | "Running";
};

type WorkspaceView = "registers" | "rules";

const defaultForm: NewSlaveForm = {
  protocol: "tcp",
  name: "TCP Slave",
  unitId: 1,
  tcpPort: 1502,
  portName: "COM1",
  baudRate: 9600,
  parity: "None",
  dataBits: 8,
  stopBits: 1,
};

function nowText() {
  return new Date().toLocaleTimeString("en-GB", { hour12: false });
}

function isTauriUnavailable(error: unknown) {
  return String(error).includes("invoke");
}

function toTrafficStatus(status: string): TrafficRow["status"] {
  if (status === "OK") {
    return "OK";
  }
  if (status.startsWith("Exception")) {
    return "Exception";
  }
  return "Transport";
}

function projectNameFromPath(path: string) {
  const fileName = path.split(/[\\/]/).pop() || "Modbus project";
  return fileName.replace(/\.mbsim$/i, "") || "Modbus project";
}

function normalizeDataValue(area: DataAreaKey, value: number) {
  if (area === "coils" || area === "discreteInputs") {
    return value === 0 ? 0 : 1;
  }

  if (!Number.isFinite(value)) {
    return 0;
  }

  return Math.max(0, Math.min(65535, Math.trunc(value)));
}

export function Workbench() {
  const [language, setLanguage] = useState<Language>(() =>
    detectInitialLanguage(),
  );
  const t = messages[language];
  const [slaves, setSlaves] = useState<UiSlave[]>([]);
  const [selectedId, setSelectedId] = useState<string>();
  const [activeArea, setActiveArea] =
    useState<DataAreaKey>("holdingRegisters");
  const [ports, setPorts] = useState<SerialPortInfo[]>([]);
  const [form, setForm] = useState<NewSlaveForm>(defaultForm);
  const [isDialogOpen, setIsDialogOpen] = useState(false);
  const [isImportOpen, setIsImportOpen] = useState(false);
  const [isBusy, setIsBusy] = useState(false);
  const [isTestingPort, setIsTestingPort] = useState(false);
  const [isDesktopApiAvailable, setIsDesktopApiAvailable] = useState(true);
  const [statusText, setStatusText] = useState(
    () => messages[detectInitialLanguage()].statusMessages.ready,
  );
  const [workspaceView, setWorkspaceView] =
    useState<WorkspaceView>("registers");
  const [trafficLogPath, setTrafficLogPath] = useState<string>();
  const [trafficRows, setTrafficRows] = useState<TrafficRow[]>([]);
  const [registerRows, setRegisterRows] = useState<RegisterGridRow[]>();

  const selectedSlave = useMemo(
    () => slaves.find((slave) => slave.id === selectedId),
    [selectedId, slaves],
  );

  const addLog = useCallback(
    (slave: string, unitId: number, functionCode: string, status: TrafficRow["status"]) => {
      setTrafficRows((rows) => [
        {
          id: `ui-${crypto.randomUUID()}`,
          at: nowText(),
          slave,
          unitId,
          functionCode,
          requestHex: "",
          responseHex: "",
          status,
          elapsedMs: 0,
        },
        ...rows,
      ]);
    },
    [],
  );

  const refreshSlaves = useCallback(async () => {
    try {
      const summaries = await listSlaves();
      setIsDesktopApiAvailable(true);
      setSlaves((current) => {
        const currentStatus = new Map(
          current.map((slave) => [slave.id, slave.status] as const),
        );
        return summaries.map((slave) => ({
          ...slave,
          status: slave.status ?? currentStatus.get(slave.id) ?? "Stopped",
        }));
      });
      setSelectedId((current) =>
        summaries.some((slave) => slave.id === current)
          ? current
          : summaries[0]?.id,
      );
    } catch (error) {
      setIsDesktopApiAvailable(false);
      setStatusText(t.statusMessages.browserPreview);
    }
  }, [t]);

  const refreshPorts = useCallback(async () => {
    try {
      const serialPorts = await listSerialPorts();
      setIsDesktopApiAvailable(true);
      setPorts(serialPorts);
      setForm((current) => ({
        ...current,
        portName: current.portName || serialPorts[0]?.portName || "COM1",
      }));
      setStatusText(
        serialPorts.length === 0
          ? t.statusMessages.noSerialPorts
          : t.statusMessages.serialPortsFound(serialPorts.length),
      );
    } catch (error) {
      setIsDesktopApiAvailable(false);
      setPorts([]);
      setStatusText(t.statusMessages.browserSerialList);
    }
  }, [t]);

  const refreshDataValues = useCallback(
    async (id = selectedId, area = activeArea) => {
      if (!id || !isDesktopApiAvailable) {
        return;
      }

      try {
        const values = await readDataArea(id, area, 0, 64);
        setRegisterRows(values.map((row) => ({ ...row, note: "" })));
      } catch (error) {
        if (isTauriUnavailable(error)) {
          setIsDesktopApiAvailable(false);
        }
      }
    },
    [activeArea, isDesktopApiAvailable, selectedId],
  );

  const refreshTraffic = useCallback(
    async (id = selectedId) => {
      if (!id || !isDesktopApiAvailable) {
        return;
      }

      try {
        const events = await listTrafficEvents(id);
        const protocolRows: TrafficRow[] = events.map((event) => ({
          id: event.id,
          at: event.at,
          slave: event.slaveName,
          unitId: event.unitId,
          functionCode: event.functionCode,
          requestHex: event.requestHex,
          responseHex: event.responseHex,
          status: toTrafficStatus(event.status),
          elapsedMs: event.elapsedMs,
        }));
        setTrafficRows((current) => [
          ...protocolRows,
          ...current.filter((row) => row.id.startsWith("ui-")),
        ].slice(0, 200));
      } catch (error) {
        if (isTauriUnavailable(error)) {
          setIsDesktopApiAvailable(false);
        }
      }
    },
    [isDesktopApiAvailable, selectedId],
  );

  useEffect(() => {
    void refreshSlaves();
    void refreshPorts();
  }, [refreshPorts, refreshSlaves]);

  useEffect(() => {
    if (!isDesktopApiAvailable) {
      return;
    }

    void getTrafficLogInfo()
      .then((info) => setTrafficLogPath(info.enabled ? info.path : undefined))
      .catch((error) => {
        if (isTauriUnavailable(error)) {
          setIsDesktopApiAvailable(false);
        }
      });
  }, [isDesktopApiAvailable]);

  useEffect(() => {
    setRegisterRows(undefined);
    void refreshDataValues(selectedId, activeArea);
    void refreshTraffic(selectedId);
  }, [activeArea, refreshDataValues, refreshTraffic, selectedId]);

  useEffect(() => {
    if (!selectedSlave || selectedSlave.status !== "Running") {
      return undefined;
    }

    const timer = window.setInterval(() => {
      void refreshDataValues(selectedSlave.id, activeArea);
      void refreshTraffic(selectedSlave.id);
    }, 750);

    return () => window.clearInterval(timer);
  }, [activeArea, refreshDataValues, refreshTraffic, selectedSlave]);

  const openNewSlaveDialog = () => {
    setIsDialogOpen(true);
    void refreshPorts();
  };

  const createPreviewSlave = (name: string) => {
    const previewSlave: UiSlave = {
      id: crypto.randomUUID(),
      name,
      unitId: form.unitId,
      transport: form.protocol,
      endpoint:
        form.protocol === "tcp"
          ? `127.0.0.1:${form.tcpPort}`
          : `${form.portName.trim() || "COM1"} @ ${form.baudRate}`,
      status: "Stopped",
    };

    setSlaves((current) => [previewSlave, ...current]);
    setSelectedId(previewSlave.id);
    setIsDialogOpen(false);
    setStatusText(t.statusMessages.createdPreview(name));
    addLog(name, form.unitId, form.protocol === "tcp" ? "TCP" : "RTU", "OK");
  };

  const handleCreateSlave = async () => {
    setIsBusy(true);
    const name = form.name.trim() || `${form.protocol.toUpperCase()} Slave`;
    try {
      if (!isDesktopApiAvailable) {
        createPreviewSlave(name);
        return;
      }

      const id =
        form.protocol === "tcp"
          ? await createTcpSlave({
              name,
              unitId: form.unitId,
              port: form.tcpPort,
            })
          : await createRtuSlave({
              name,
              unitId: form.unitId,
              portName: form.portName.trim(),
              baudRate: form.baudRate,
              parity: form.parity,
              dataBits: form.dataBits,
              stopBits: form.stopBits,
            });

      await refreshSlaves();
      setSelectedId(id);
      void refreshDataValues(id, activeArea);
      void refreshTraffic(id);
      setIsDialogOpen(false);
      setStatusText(t.statusMessages.created(name));
      addLog(name, form.unitId, form.protocol === "tcp" ? "TCP" : "RTU", "OK");
    } catch (error) {
      if (isTauriUnavailable(error)) {
        setIsDesktopApiAvailable(false);
        createPreviewSlave(name);
        return;
      }
      setStatusText(t.statusMessages.createFailed(String(error)));
    } finally {
      setIsBusy(false);
    }
  };

  const handleTestPort = async () => {
    setIsTestingPort(true);
    try {
      if (!isDesktopApiAvailable) {
        setStatusText(t.statusMessages.openDesktopForSerial);
        addLog(form.name || "RTU Slave", form.unitId, "RTU test", "Transport");
        return;
      }

      const message = await testRtuPort({
        portName: form.portName.trim(),
        baudRate: form.baudRate,
      });
      setStatusText(message);
      addLog(form.name || "RTU Slave", form.unitId, "RTU test", "OK");
    } catch (error) {
      if (isTauriUnavailable(error)) {
        setIsDesktopApiAvailable(false);
        setStatusText(t.statusMessages.openDesktopForSerial);
        addLog(form.name || "RTU Slave", form.unitId, "RTU test", "Transport");
        return;
      }
      setStatusText(t.statusMessages.serialTestFailed(String(error)));
      addLog(form.name || "RTU Slave", form.unitId, "RTU test", "Exception");
    } finally {
      setIsTestingPort(false);
    }
  };

  const handleSaveProject = async () => {
    if (!isDesktopApiAvailable) {
      setStatusText(t.statusMessages.openDesktopToSave);
      return;
    }

    try {
      const path = await saveFileDialog({
        title: t.statusMessages.saveTitle,
        defaultPath: "modbus-project.mbsim",
        filters: [
          {
            name: t.statusMessages.projectFilterName,
            extensions: ["mbsim"],
          },
        ],
      });
      if (!path) {
        setStatusText(t.statusMessages.saveCanceled);
        return;
      }

      const result = await saveProject(path, projectNameFromPath(path));
      setStatusText(t.statusMessages.saved(result.slaveCount, result.path));
    } catch (error) {
      if (isTauriUnavailable(error)) {
        setIsDesktopApiAvailable(false);
      }
      setStatusText(t.statusMessages.saveFailed(String(error)));
    }
  };

  const handleOpenProject = async () => {
    if (!isDesktopApiAvailable) {
      setStatusText(t.statusMessages.openDesktopToOpen);
      return;
    }

    try {
      const path = await openFileDialog({
        title: t.statusMessages.openTitle,
        multiple: false,
        filters: [
          {
            name: t.statusMessages.projectFilterName,
            extensions: ["mbsim"],
          },
        ],
      });
      if (typeof path !== "string") {
        setStatusText(t.statusMessages.openCanceled);
        return;
      }

      const result = await openProject(path);
      await refreshSlaves();
      setTrafficRows([]);
      setRegisterRows(undefined);
      setStatusText(t.statusMessages.opened(result.name, result.slaveCount));
    } catch (error) {
      if (isTauriUnavailable(error)) {
        setIsDesktopApiAvailable(false);
      }
      setStatusText(t.statusMessages.openFailed(String(error)));
    }
  };

  const setSelectedStatus = async (status: UiSlave["status"]) => {
    if (!selectedSlave) {
      setStatusText(t.statusMessages.selectSlaveFirst);
      return;
    }

    try {
      const result =
        status === "Running"
          ? await startSlave(selectedSlave.id)
          : await stopSlave(selectedSlave.id);
      setSlaves((current) =>
        current.map((slave) =>
          slave.id === selectedSlave.id
            ? { ...slave, status: result.status }
            : slave,
        ),
      );
      setStatusText(result.message);
      void refreshDataValues(selectedSlave.id, activeArea);
      void refreshTraffic(selectedSlave.id);
      addLog(selectedSlave.name, selectedSlave.unitId, result.status, "Transport");
    } catch (error) {
      if (isTauriUnavailable(error)) {
        setSlaves((current) =>
          current.map((slave) =>
            slave.id === selectedSlave.id ? { ...slave, status } : slave,
          ),
        );
        setStatusText(t.statusMessages.previewStatus(selectedSlave.name, status));
        addLog(selectedSlave.name, selectedSlave.unitId, status, "Transport");
        return;
      }
      setStatusText(t.statusMessages.controlFailed(String(error)));
      addLog(selectedSlave.name, selectedSlave.unitId, status, "Exception");
    }
  };

  const handleDataValueChange = async (address: number, value: number) => {
    if (!selectedId) {
      return;
    }

    const normalizedValue = normalizeDataValue(activeArea, value);
    if (!isDesktopApiAvailable) {
      setRegisterRows((rows) =>
        rows?.map((row) =>
          row.address === address ? { ...row, value: normalizedValue } : row,
        ),
      );
      setStatusText(
        t.statusMessages.valueUpdated(
          t.dataAreas[activeArea],
          address,
          normalizedValue,
        ),
      );
      return;
    }

    try {
      const updated = await writeDataValue(
        selectedId,
        activeArea,
        address,
        normalizedValue,
      );
      setRegisterRows((rows) =>
        rows?.map((row) =>
          row.address === updated.address
            ? { ...row, value: updated.value, note: row.note }
            : row,
        ),
      );
      setStatusText(
        t.statusMessages.valueUpdated(
          t.dataAreas[activeArea],
          updated.address,
          updated.value,
        ),
      );
    } catch (error) {
      if (isTauriUnavailable(error)) {
        setIsDesktopApiAvailable(false);
      }
      setStatusText(t.statusMessages.valueUpdateFailed(String(error)));
    }
  };

  return (
    <main className="app-shell">
      <Toolbar
        canControl={Boolean(selectedSlave)}
        labels={t.toolbar}
        language={language}
        onLanguageChange={setLanguage}
        onImport={() => setIsImportOpen(true)}
        onNewSlave={openNewSlaveDialog}
        onOpenProject={() => void handleOpenProject()}
        onSaveProject={() => void handleSaveProject()}
        onStart={() => void setSelectedStatus("Running")}
        onStop={() => void setSelectedStatus("Stopped")}
      />
      <div className="workbench">
        <Sidebar
          labels={t.sidebar}
          selectedId={selectedId}
          slaves={slaves}
          onSelect={setSelectedId}
        />
        <section
          className="main-pane"
          aria-label={
            workspaceView === "rules"
              ? t.workbench.rulesWorkspace
              : t.workbench.registerWorkspace
          }
        >
          <div className="tab-bar">
            <div className="tab-strip" role="tablist" aria-label={t.workbench.openSlaves}>
              {selectedSlave ? (
                <button
                  type="button"
                  className="tab active"
                  role="tab"
                  id="slave-1-tab"
                  aria-selected="true"
                  aria-controls="slave-1-panel"
                >
                  {selectedSlave.name}
                </button>
              ) : (
                <span className="tab-placeholder">{t.workbench.noActiveSlave}</span>
              )}
            </div>
            <button
              type="button"
              className="tab tab-add"
              aria-label={t.workbench.addSlave}
              onClick={openNewSlaveDialog}
            >
              +
            </button>
          </div>
          <div className="workspace-control-row">
            <div
              className="workspace-switch"
              role="tablist"
              aria-label={t.workbench.workspaceView}
            >
              <button
                type="button"
                className={workspaceView === "registers" ? "active" : ""}
                role="tab"
                aria-selected={workspaceView === "registers"}
                onClick={() => setWorkspaceView("registers")}
              >
                {t.workbench.registersView}
              </button>
              <button
                type="button"
                className={workspaceView === "rules" ? "active" : ""}
                role="tab"
                aria-selected={workspaceView === "rules"}
                onClick={() => setWorkspaceView("rules")}
              >
                {t.workbench.rulesView}
              </button>
            </div>
            {workspaceView === "registers" ? (
              <div
                className="data-area-tabs"
                role="tablist"
                aria-label={t.workbench.dataAreas}
              >
                {dataAreaKeys.map((area) => (
                  <button
                    type="button"
                    className={area === activeArea ? "active" : ""}
                    role="tab"
                    aria-selected={area === activeArea}
                    key={area}
                    onClick={() => setActiveArea(area)}
                  >
                    {t.dataAreas[area]}
                  </button>
                ))}
              </div>
            ) : null}
          </div>
          {workspaceView === "registers" ? (
            <div
              className="register-panel"
              role="tabpanel"
              id="slave-1-panel"
              aria-labelledby="slave-1-tab"
            >
              {selectedSlave ? (
                <RegisterGrid
                  area={activeArea}
                  labels={t.registerGrid}
                  rows={registerRows ?? []}
                  onValueChange={(address, value) =>
                    void handleDataValueChange(address, value)
                  }
                />
              ) : (
                <div className="empty-workspace">
                  {t.workbench.emptyWorkspace}
                </div>
              )}
            </div>
          ) : (
            <RulesPanel
              dataAreaLabels={t.dataAreas}
              isDesktopApiAvailable={isDesktopApiAvailable}
              labels={t.rules}
              selectedSlave={selectedSlave}
              onStatus={setStatusText}
            />
          )}
        </section>
        <RegisterInspector labels={t.inspector} />
      </div>
      <TrafficLog
        labels={t.traffic}
        logPath={trafficLogPath}
        rows={trafficRows}
      />
      <div className="status-bar" role="status">
        {statusText}
      </div>
      {isDialogOpen ? (
        <NewSlaveDialog
          form={form}
          labels={t.newSlave}
          ports={ports}
          isBusy={isBusy}
          isTestingPort={isTestingPort}
          onChange={setForm}
          onClose={() => setIsDialogOpen(false)}
          onRefreshPorts={refreshPorts}
          onSubmit={handleCreateSlave}
          onTestPort={handleTestPort}
        />
      ) : null}
      <ImportDialog
        labels={t.importDialog}
        open={isImportOpen}
        onClose={() => setIsImportOpen(false)}
      />
    </main>
  );
}
