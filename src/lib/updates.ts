/** Aggiornamenti di firmware, BIOS/UEFI o microcodice: Cobalto non li installa mai (stessa regola del nucleo Rust). */
export function isFirmware(title: string, categories: string): boolean {
  return /firmware|bios|uefi|microcode|microcodice/i.test(`${title} ${categories}`);
}
