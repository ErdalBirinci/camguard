import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { Button, Metric, Panel, StatusBadge, Toggle } from "./ui";

describe("UI primitives", () => {
  it("renders the correct status tone and label", () => {
    render(<StatusBadge status="critical" label="Camera disconnected" />);
    const badge = screen.getByText("Camera disconnected");
    expect(badge).toBeInTheDocument();
    expect(badge.className).toContain("rose");
  });

  it("never styles unknown as healthy", () => {
    render(<StatusBadge status="unknown" />);
    const badge = screen.getByText("Unknown");
    expect(badge.className).toContain("slate");
    expect(badge.className).not.toContain("emerald");
  });

  it("renders panel title and children", () => {
    render(
      <Panel title="Camera Status">
        <span>Body content</span>
      </Panel>,
    );
    expect(screen.getByText("Camera Status")).toBeInTheDocument();
    expect(screen.getByText("Body content")).toBeInTheDocument();
  });

  it("toggles a switch", () => {
    const onChange = vi.fn();
    render(<Toggle checked={false} onChange={onChange} label="Meeting in Progress" />);
    const sw = screen.getByRole("switch");
    expect(sw).toHaveAttribute("aria-checked", "false");
    fireEvent.click(sw);
    expect(onChange).toHaveBeenCalledWith(true);
  });

  it("disables a button when asked", () => {
    const onClick = vi.fn();
    render(
      <Button disabled onClick={onClick}>
        Save
      </Button>,
    );
    fireEvent.click(screen.getByText("Save"));
    expect(onClick).not.toHaveBeenCalled();
  });

  it("renders a metric with unit and sub text", () => {
    render(<Metric label="Latency" value="42" unit="ms" sub="warn 100 ms" />);
    expect(screen.getByText("Latency")).toBeInTheDocument();
    expect(screen.getByText("42")).toBeInTheDocument();
    expect(screen.getByText("ms")).toBeInTheDocument();
    expect(screen.getByText("warn 100 ms")).toBeInTheDocument();
  });
});
