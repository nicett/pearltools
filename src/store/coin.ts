import { create } from "zustand";
import type { Coin } from "@/api/coin";

interface CoinState {
  activeCoin: Coin;
  isSwitching: boolean;
  setActiveCoin: (c: Coin) => void;
  setSwitching: (v: boolean) => void;
}

export const useCoinStore = create<CoinState>((set) => ({
  activeCoin: "prl",
  isSwitching: false,
  setActiveCoin: (c) => set({ activeCoin: c }),
  setSwitching: (v) => set({ isSwitching: v }),
}));