// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { ErrorBoundary } from "./ErrorBoundary";

let broken = true;
function Fragile() {
  if (broken) throw new Error("dato inatteso");
  return <p>Pagina a posto</p>;
}

beforeEach(() => { broken = true; vi.spyOn(console, "error").mockImplementation(() => undefined); });
afterEach(() => { cleanup(); vi.restoreAllMocks(); });

it("un errore in una pagina non toglie il resto della finestra", () => {
  render(<><nav>Barra</nav><ErrorBoundary><Fragile /></ErrorBoundary></>);
  expect(screen.getByText("Barra")).toBeTruthy();
  expect(screen.getByRole("alert").textContent).toContain("dato inatteso");
});

it("«Riprova» rimostra la pagina quando il problema è passato", () => {
  render(<ErrorBoundary><Fragile /></ErrorBoundary>);
  broken = false;
  fireEvent.click(screen.getByRole("button", { name: "Riprova" }));
  expect(screen.getByText("Pagina a posto")).toBeTruthy();
});

it("cambiando pagina (chiave diversa) l'errore non resta", () => {
  const { rerender } = render(<ErrorBoundary key="a"><Fragile /></ErrorBoundary>);
  rerender(<ErrorBoundary key="b"><p>Altra pagina</p></ErrorBoundary>);
  expect(screen.getByText("Altra pagina")).toBeTruthy();
});
