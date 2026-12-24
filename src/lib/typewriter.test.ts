import { describe, expect, it } from "vitest";
import { typeSteps } from "./typewriter";

describe("frase scritta a macchina", () => {
  it("con animazioni calme compare intera", () => {
    expect(typeSteps("Ciao a te", true)).toEqual(["Ciao a te"]);
  });
  it("altrimenti una parola alla volta", () => {
    expect(typeSteps("Ciao a te", false)).toEqual(["Ciao", "Ciao a", "Ciao a te"]);
  });
  it("frase vuota", () => {
    expect(typeSteps("", false)).toEqual([""]);
  });
});
