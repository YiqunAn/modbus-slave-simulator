import { describe, expect, it } from "vitest";
import { formatRegisterValue } from "./formatting";

describe("formatRegisterValue", () => {
  it("formats uint16", () => {
    expect(formatRegisterValue([65535], "uint16")).toBe("65535");
  });

  it("formats int16", () => {
    expect(formatRegisterValue([65535], "int16")).toBe("-1");
  });

  it("formats hex", () => {
    expect(formatRegisterValue([4660], "hex")).toBe("0x1234");
  });
});
