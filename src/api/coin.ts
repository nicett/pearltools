export type Coin = "prl" | "mdl";

export const COIN_META: Record<
  Coin,
  { hrp: string; symbol: string; atomUnit: string; decimals: number }
> = {
  prl: { hrp: "prl", symbol: "PRL", atomUnit: "sat", decimals: 8 },
  mdl: { hrp: "mdl", symbol: "MDL", atomUnit: "grain", decimals: 8 },
};