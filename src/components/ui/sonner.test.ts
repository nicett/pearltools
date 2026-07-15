import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it, vi } from "vitest";
import { TOASTER_LAYOUT, Toaster } from "@/components/ui/sonner";

const { capturedSonnerProps } = vi.hoisted(() => ({
  capturedSonnerProps: {
    current: undefined as Record<string, unknown> | undefined,
  },
}));

vi.mock("next-themes", () => ({
  useTheme: () => ({ theme: "dark" }),
}));

vi.mock("sonner", async () => {
  const { createElement } = await import("react");

  return {
    Toaster: (props: Record<string, unknown>) => {
      capturedSonnerProps.current = props;
      return createElement("div");
    },
  };
});

describe("TOASTER_LAYOUT", () => {
  it("keeps notifications below the header at the upper-right", () => {
    expect(TOASTER_LAYOUT).toEqual({
      position: "top-right",
      offset: { top: 52, right: 12 },
      mobileOffset: { top: 52, right: 12, left: 12 },
    });
  });

  it("keeps the shared layout when callers provide conflicting positions", () => {
    capturedSonnerProps.current = undefined;

    renderToStaticMarkup(
      createElement(Toaster, {
        position: "bottom-left",
        offset: { bottom: 24, left: 24 },
        mobileOffset: { bottom: 20, right: 20, left: 20 },
      }),
    );

    expect(capturedSonnerProps.current).toMatchObject(TOASTER_LAYOUT);
  });
});
