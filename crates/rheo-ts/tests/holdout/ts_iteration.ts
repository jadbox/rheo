//! S3.3 holdout: TypeScript accumulator and build loops, never used by the corpus.

export interface LedgerEntry {
  readonly amount: number;
  readonly subject: string;
}

export function totalAmount(entries: LedgerEntry[]): number {
  let total = 0;
  for (const entry of entries) {
    total += entry.amount;
  }
  return total;
}

export function subjects(entries: LedgerEntry[]): string[] {
  const out: string[] = [];
  for (const entry of entries) {
    out.push(entry.subject);
  }
  return out;
}
