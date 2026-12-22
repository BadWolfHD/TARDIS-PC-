// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { Toasts } from "../components/ui";
import { AppProvider, useApp } from "./store";

vi.mock("./api", () => ({
  call: (cmd: string) => (cmd === "settings_set" ? Promise.reject(new Error("disco pieno")) : Promise.resolve(cmd === "devices_list" ? [] : cmd === "settings_get" ? {} : { local_device_id: "x", scan_state: {} })),
  onSample: () => () => undefined,
}));
afterEach(cleanup);

function ThemeButton() {
  const { setTheme } = useApp();
  return <button onClick={() => setTheme("light")}>Chiaro</button>;
}

it("se un'impostazione non si salva, l'utente lo vede", async () => {
  render(<AppProvider><ThemeButton /><Toasts /></AppProvider>);
  fireEvent.click(screen.getByText("Chiaro"));
  expect(await screen.findByText(/Impostazione non salvata: disco pieno/)).toBeTruthy();
});
