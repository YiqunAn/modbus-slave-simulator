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

  it("formats empty register lists as zero-value words", () => {
    expect(formatRegisterValue([], "uint16")).toBe("0");
    expect(formatRegisterValue([], "hex")).toBe("0x0000");
    expect(formatRegisterValue([], "binary")).toBe("0b0000000000000000");
  });

  it("masks register values to 16 bits before formatting", () => {
    expect(formatRegisterValue([0x1ffff], "uint16")).toBe("65535");
    expect(formatRegisterValue([0x1abcd], "hex")).toBe("0xABCD");
  });

  it("formats binary values as 16-bit words", () => {
    expect(formatRegisterValue([5], "binary")).toBe("0b0000000000000101");
  });

  it("formats int16 boundary values", () => {
    expect(formatRegisterValue([0x7fff], "int16")).toBe("32767");
    expect(formatRegisterValue([0x8000], "int16")).toBe("-32768");
  });
});
