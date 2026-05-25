export type AddressBase = "zero" | "one";

export function displayAddress(
  protocolAddress: number,
  base: AddressBase,
): number {
  return base === "one" ? protocolAddress + 1 : protocolAddress;
}

export function protocolAddress(
  displayedAddress: number,
  base: AddressBase,
): number {
  return base === "one" ? displayedAddress - 1 : displayedAddress;
}
