export type Coin = "prl" | "mdl";

export const COIN_META: Record<
  Coin,
  { hrp: string; symbol: string; atomUnit: string; decimals: number }
> = {
  prl: { hrp: "prl", symbol: "PRL", atomUnit: "sat", decimals: 8 },
  mdl: { hrp: "mdl", symbol: "MDL", atomUnit: "grain", decimals: 8 },
};

/** 各币种对应的 SafeTrade 默认交易对（对 USDT 报价）。 */
const COIN_MARKET: Record<Coin, string> = {
  prl: "prlusdt",
  mdl: "mdlusdt",
};

/** 币种 → SafeTrade market id（如 prl → prlusdt，mdl → mdlusdt）。 */
export function coinToMarket(coin: Coin): string {
  return COIN_MARKET[coin] ?? COIN_MARKET.prl;
}

/** 从 SafeTrade market id 切分出 base/quote（如 prlusdt → {base:"prl", quote:"usdt"}）。 */
export function splitMarket(market: string): { base: string; quote: string } {
  const m = market.toLowerCase();
  const quotes = ["usdt", "usdc", "btc", "eth", "bnb"];
  for (const q of quotes) {
    if (m.endsWith(q) && m.length > q.length) {
      return { base: m.slice(0, m.length - q.length), quote: q };
    }
  }
  return { base: m, quote: "" };
}
