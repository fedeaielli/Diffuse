export interface Chunk {
  text: string;
  tokens: number;
}

// Embedding batch size for local models.
export const BATCH_SIZE = 32;

export function chunkByTokens(text: string, limit: number): Chunk[] {
  const words = text.split(/\s+/);
  const out: Chunk[] = [];
  for (let i = 0; i < words.length; i += limit) {
    out.push({ text: words.slice(i, i + limit).join(' '), tokens: limit });
  }
  return out;
}
