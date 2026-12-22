// @vitest-environment jsdom
import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { AppProvider } from "../lib/store";
import type { UpdateItem } from "../lib/types";
import { WinUpdatePanel } from "./FixPanels";

const item = (id: string, title: string, kind: string): UpdateItem => ({ id, title, kind, categories: "", reboot: false, kb: "", driver_manufacturer: "", driver_model: "", severity: "" });
const answers: Record<string, unknown> = {
  app_info: { is_windows: true, is_admin: true, local_device_id: "x", scan_state: {} },
  devices_list: [],
  settings_get: {},
  updates_get: { scanned_ms: 1, error: null, verified_by: "", items: [item("a", "Aggiornamento cumulativo", "software"), item("b", "Scheda audio", "driver"), item("c", "Firmware di sistema", "driver")] },
  updates_install_get: { running_since_ms: null, busy_with_other: false, last: null, is_admin: true, available: true },
};
vi.mock("../lib/api", () => ({ call: (cmd: string) => Promise.resolve(answers[cmd]), onSample: () => () => undefined }));

afterEach(cleanup);

it("preseleziona gli aggiornamenti di Windows, mai driver o firmware", async () => {
  render(<AppProvider><WinUpdatePanel onDone={() => undefined} /></AppProvider>);
  await screen.findByText("Scheda audio");
  expect((screen.getAllByRole("checkbox") as HTMLInputElement[]).slice(0, 3).map((b) => b.checked)).toEqual([true, false, false]);
});
