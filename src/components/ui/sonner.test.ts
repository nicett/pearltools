import { describe, expect, it } from "vitest";
import { TOASTER_LAYOUT } from "@/components/ui/sonner";

describe("TOASTER_LAYOUT", () => {
  it("keeps notifications below the header at the upper-right", () => {
    expect(TOASTER_LAYOUT).toEqual({
      position: "top-right",
      offset: { top: 52, right: 12 },
      mobileOffset: { top: 52, right: 12, left: 12 },
    });
  });
});
