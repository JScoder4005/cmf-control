import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import App from "./App";

describe("App (demo backend)", () => {
  it("renders connected state and reflects a change from the backend", async () => {
    render(<App />);
    expect(await screen.findByText("CONNECTED")).toBeInTheDocument();
    const max = screen.getByRole("button", { name: /max anc/i });
    expect(max).toHaveAttribute("aria-pressed", "false");
    fireEvent.click(max);
    expect(await screen.findByRole("button", { name: /max anc/i, pressed: true })).toBeInTheDocument();
  });

  it("shows custom EQ only for the Custom preset", async () => {
    render(<App />);
    await screen.findByText("CONNECTED");
    expect(screen.queryByRole("slider", { name: "bass gain" })).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Custom" }));
    expect(await screen.findByRole("slider", { name: "bass gain" })).toBeInTheDocument();
  });
});
