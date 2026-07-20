import { describe, expect, it } from "vitest";
import {
  compareDecimals,
  decimalStep,
  percentOfDecimal,
  productExceeds,
  quoteToBaseAmount,
  truncateDecimal,
} from "@/lib/marketPrecision";

describe("market precision helpers", () => {
  it("derives input steps from API precision", () => {
    expect(decimalStep(0)).toBe("1");
    expect(decimalStep(2)).toBe("0.01");
    expect(decimalStep(8)).toBe("0.00000001");
  });

  it("truncates instead of rounding past exchange precision", () => {
    expect(truncateDecimal("12.345678", 4)).toBe("12.3456");
    expect(truncateDecimal("12", 2)).toBe("12.00");
    expect(truncateDecimal("invalid", 2)).toBeNull();
  });

  it("calculates sell MAX with exact decimal arithmetic", () => {
    expect(percentOfDecimal("1.23456789", 100, 4)).toBe("1.2345");
    expect(percentOfDecimal("1.23456789", 25, 6)).toBe("0.308641");
  });

  it("calculates buy MAX and always rounds the base amount down", () => {
    expect(quoteToBaseAmount("10", 100, "3", 4)).toBe("3.3333");
    expect(quoteToBaseAmount("0.3", 100, "0.1", 8)).toBe("3.00000000");
  });

  it("compares balances and totals without binary floating point", () => {
    expect(compareDecimals("1.0000", "1")).toBe(0);
    expect(compareDecimals("0.9999", "1")).toBe(-1);
    expect(productExceeds("3", "3.3333", "10")).toBe(false);
    expect(productExceeds("3", "3.3334", "10")).toBe(true);
  });
});
