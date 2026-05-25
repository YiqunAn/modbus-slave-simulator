export type ValueFormat =
  | "uint16"
  | "int16"
  | "uint32"
  | "int32"
  | "float32"
  | "float64"
  | "hex"
  | "binary"
  | "string";

export function formatRegisterValue(
  registers: number[],
  format: ValueFormat,
): string {
  const first = registers[0] ?? 0;

  switch (format) {
    case "uint16":
      return String(first & 0xffff);
    case "int16": {
      const value = first & 0xffff;
      return String(value > 0x7fff ? value - 0x10000 : value);
    }
    case "hex":
      return `0x${(first & 0xffff).toString(16).padStart(4, "0").toUpperCase()}`;
    case "binary":
      return `0b${(first & 0xffff).toString(2).padStart(16, "0")}`;
    case "uint32":
    case "int32":
    case "float32":
    case "float64":
    case "string":
      return registers
        .map((value) => (value & 0xffff).toString(16).padStart(4, "0"))
        .join(" ");
  }

  const exhaustiveFormat: never = format;
  return exhaustiveFormat;
}
