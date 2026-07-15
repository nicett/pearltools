# Toast Position Fix Design

## Context

PearlTools uses a single Sonner `Toaster` mounted in `src/main.tsx`. Approximately
40 business-level calls across wallet, exchange, settings, and setup pages publish
notifications through that shared instance. Individual calls do not override their
position.

The application uses a one-screen layout with a 40px top navigation bar and hidden
root overflow. Notifications must therefore remain visible relative to the desktop
window and must not require scrolling or looking at the bottom of a page.

## Goal

Display every existing and future Sonner notification at the upper-right of the
application window, below the navigation bar, without changing business-level toast
calls.

## Design

Configure the shared `Toaster` with Sonner's supported positioning API:

- `position`: `top-right`
- desktop offset: 52px from the top and 12px from the right
- mobile offset: the same 52px top and 12px horizontal safety margin

The 52px top offset consists of the 40px application header plus a 12px visual gap.
Sonner already renders its viewport with `position: fixed` and a sufficiently high
z-index, so no global CSS override or custom portal is required.

Existing theme integration, rich colors, icons, animation, duration, stacking, and
dismiss behavior remain unchanged.

## Scope

In scope:

- Centralize the upper-right position and offsets in the shared Toaster component.
- Preserve all current `toast.success`, `toast.error`, and `toast.info` call sites.
- Add a frontend regression test for the shared positioning configuration.
- Verify the focused test, complete frontend test command, type-check, and production
  build.

Out of scope:

- Rewriting notification messages or error mapping.
- Replacing Sonner or adding a custom notification portal.
- Changing colors, icons, duration, stacking behavior, or navigation layout.
- Refactoring unrelated UI components.

## Testing Strategy

Expose the shared Toaster defaults as an immutable configuration consumed directly
by the component. A Vitest regression test will assert the position and desktop/mobile
offset contract. The test must fail before the implementation is added, then pass
after the component consumes the configuration.

Verification commands:

```text
pnpm test -- --run
pnpm build
```

## Acceptance Criteria

1. All notifications use the upper-right position without per-call configuration.
2. Notifications begin 52px below the window top and 12px from the right edge.
3. Small windows retain the same top clearance and horizontal safety margin.
4. Notifications remain fixed to the application viewport and do not require page
   scrolling.
5. Existing visual styling and notification semantics are unchanged.
6. Frontend regression tests and the production build pass.
