import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";

vi.mock("../services/api", () => ({
  api: {
    getNetworkChart: vi.fn().mockResolvedValue([]),
    getCameraEventChart: vi.fn().mockResolvedValue([]),
    getIncidentFrequency: vi.fn().mockResolvedValue([]),
  },
}));

import { DashboardPage } from "./Dashboard";
import { makeSnapshot } from "../test/fixtures";

describe("DashboardPage", () => {
  it("renders live camera, network, meeting and recovery status", () => {
    render(<DashboardPage snapshot={makeSnapshot()} onNavigate={() => {}} />);

    expect(screen.getByText("Camera Status")).toBeInTheDocument();
    expect(screen.getAllByText("Insta360 Link 2").length).toBeGreaterThan(0);
    expect(screen.getAllByText(/Network stable/).length).toBeGreaterThan(0);
    expect(screen.getAllByText("No meeting detected").length).toBeGreaterThan(0);
    expect(screen.getAllByText("Idle").length).toBeGreaterThan(0);
    expect(screen.getAllByText(/2[45] ms/).length).toBeGreaterThan(0);
  });

  it("shows unknown and unverified states instead of fake healthy values", () => {
    const snap = makeSnapshot({
      camera: {
        ...makeSnapshot().camera,
        status: "unverified",
        statusLabel: "Insta360 Link 2 connected · stream not verified",
        stream: { state: "unknown", detail: "Stream not verified yet", lastVerifiedAt: null },
      },
      network: {
        ...makeSnapshot().network,
        status: "unknown",
        statusLabel: "Waiting for first check",
        latencyMs: null,
        jitterMs: null,
        lossPct: null,
        internetAvailable: null,
        gatewayReachable: null,
      },
    });
    render(<DashboardPage snapshot={snap} onNavigate={() => {}} />);
    expect(screen.getAllByText("Unknown").length).toBeGreaterThan(0);
    expect(screen.getAllByText("—").length).toBeGreaterThan(0);
    expect(screen.getByText(/never shows Healthy without supporting evidence/i)).toBeInTheDocument();
  });

  it("shows the active incident and opens the recovery center", () => {
    const onNavigate = vi.fn();
    const snap = makeSnapshot({
      activeIncident: {
        id: "inc-1",
        startedAt: "2026-12-25T10:30:00.000Z",
        closedAt: null,
        classification: "USB_DEVICE_REMOVAL",
        classificationLabel: "USB Device Removal",
        status: "open",
        statusLabel: "Under investigation",
        summary: "Windows reported a camera device removal event.",
        confidence: 0.85,
        cameraName: "Insta360 Link 2",
        evidenceCount: 4,
        acknowledged: false,
      },
      recovery: {
        ...makeSnapshot().recovery,
        state: "passive_wait",
        stateLabel: "Waiting for passive recovery",
        activeIncidentId: "inc-1",
      },
    });
    render(<DashboardPage snapshot={snap} onNavigate={onNavigate} />);
    expect(screen.getByText(/Active incident · USB Device Removal/)).toBeInTheDocument();
    fireEvent.click(screen.getByText("Open Recovery Center"));
    expect(onNavigate).toHaveBeenCalledWith("recovery");
  });

  it("lists recent incidents and events", () => {
    const snap = makeSnapshot({
      recentIncidents: [
        {
          id: "i1",
          startedAt: "2026-12-25T10:00:00.000Z",
          closedAt: "2026-12-25T10:00:20.000Z",
          classification: "NETWORK_INSTABILITY",
          classificationLabel: "Network Instability",
          status: "recovered_unverified",
          statusLabel: "Recovered · stream unverified",
          summary: "Camera disconnection occurred during a period of network instability.",
          confidence: 0.55,
          cameraName: "Insta360 Link 2",
          evidenceCount: 3,
          acknowledged: false,
        },
      ],
    });
    render(<DashboardPage snapshot={snap} onNavigate={() => {}} />);
    expect(screen.getByText("Recent Incidents")).toBeInTheDocument();
    expect(screen.getByText("Network Instability")).toBeInTheDocument();
    expect(screen.getByText("Stream verification succeeded: the camera delivered a frame.")).toBeInTheDocument();
  });
});
