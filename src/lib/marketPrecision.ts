interface DecimalParts {
  units: bigint;
  scale: number;
}

function precisionValue(precision: number): number {
  if (!Number.isFinite(precision)) return 0;
  return Math.max(0, Math.min(100, Math.trunc(precision)));
}

function parseDecimal(value: string): DecimalParts | null {
  const match = value.trim().match(/^\+?(\d*)(?:\.(\d*))?$/);
  if (!match || (!match[1] && !match[2])) return null;

  const integer = match[1] || "0";
  const fraction = match[2] || "";
  return {
    units: BigInt(`${integer}${fraction}`),
    scale: fraction.length,
  };
}

function powerOfTen(exponent: number): bigint {
  return 10n ** BigInt(exponent);
}

function formatScaled(units: bigint, precision: number): string {
  const scale = precisionValue(precision);
  if (scale === 0) return units.toString();

  const digits = units.toString().padStart(scale + 1, "0");
  return `${digits.slice(0, -scale)}.${digits.slice(-scale)}`;
}

export function decimalStep(precision: number): string {
  const scale = precisionValue(precision);
  return scale === 0 ? "1" : `0.${"0".repeat(scale - 1)}1`;
}

/** Truncate a non-negative decimal to an exchange-supported precision. */
export function truncateDecimal(
  value: string,
  precision: number,
): string | null {
  const parsed = parseDecimal(value);
  if (!parsed) return null;

  const scale = precisionValue(precision);
  const units =
    parsed.scale > scale
      ? parsed.units / powerOfTen(parsed.scale - scale)
      : parsed.units * powerOfTen(scale - parsed.scale);
  return formatScaled(units, scale);
}

/** Calculate balance * percent / 100 and always round down. */
export function percentOfDecimal(
  balance: string,
  percent: number,
  precision: number,
): string | null {
  const parsed = parseDecimal(balance);
  if (!parsed || !Number.isInteger(percent) || percent < 0 || percent > 100) {
    return null;
  }

  const scale = precisionValue(precision);
  const scaled =
    (parsed.units * BigInt(percent) * powerOfTen(scale)) /
    (100n * powerOfTen(parsed.scale));
  return formatScaled(scaled, scale);
}

/** Calculate quote balance * percent / price and always round down. */
export function quoteToBaseAmount(
  quoteBalance: string,
  percent: number,
  price: string,
  amountPrecision: number,
): string | null {
  const balance = parseDecimal(quoteBalance);
  const orderPrice = parseDecimal(price);
  if (
    !balance ||
    !orderPrice ||
    orderPrice.units === 0n ||
    !Number.isInteger(percent) ||
    percent < 0 ||
    percent > 100
  ) {
    return null;
  }

  const scale = precisionValue(amountPrecision);
  const scaled =
    (balance.units * BigInt(percent) * powerOfTen(orderPrice.scale + scale)) /
    (orderPrice.units * 100n * powerOfTen(balance.scale));
  return formatScaled(scaled, scale);
}

export function compareDecimals(left: string, right: string): number | null {
  const a = parseDecimal(left);
  const b = parseDecimal(right);
  if (!a || !b) return null;

  const commonScale = Math.max(a.scale, b.scale);
  const aUnits = a.units * powerOfTen(commonScale - a.scale);
  const bUnits = b.units * powerOfTen(commonScale - b.scale);
  return aUnits < bUnits ? -1 : aUnits > bUnits ? 1 : 0;
}

/** Compare price * amount with the available quote balance without floats. */
export function productExceeds(
  price: string,
  amount: string,
  available: string,
): boolean | null {
  const p = parseDecimal(price);
  const a = parseDecimal(amount);
  const balance = parseDecimal(available);
  if (!p || !a || !balance) return null;

  return (
    p.units * a.units * powerOfTen(balance.scale) >
    balance.units * powerOfTen(p.scale + a.scale)
  );
}
