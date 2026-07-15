# Toast Position Fix Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Keep every Sonner notification fixed at the upper-right of the PearlTools window, 52px below the top edge and 12px from the right edge.

**Architecture:** Preserve the single shared `Toaster` mounted by `src/main.tsx` and configure its layout through one exported immutable defaults object. All business-level `toast.*` calls continue using Sonner unchanged and inherit the shared position automatically.

**Tech Stack:** React 19, TypeScript 6, Sonner 2.0.7, Vitest 4, Vite 8

---

## File Structure

- Create `src/components/ui/sonner.test.ts`: regression contract for the global Toast position and desktop/mobile offsets.
- Modify `src/components/ui/sonner.tsx`: export and consume the immutable shared layout defaults while preserving the existing theme, colors, and icons.

### Task 1: Lock the Toast layout contract with a failing test

**Files:**
- Create: `src/components/ui/sonner.test.ts`
- Test: `src/components/ui/sonner.test.ts`

- [ ] **Step 1: Create the regression test**

```ts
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
```

- [ ] **Step 2: Run the focused test and verify RED**

Run:

```powershell
pnpm.cmd test --run src/components/ui/sonner.test.ts
```

Expected: FAIL because `src/components/ui/sonner.tsx` does not yet export `TOASTER_LAYOUT`.

- [ ] **Step 3: Confirm the failure is caused only by the missing layout contract**

Read the Vitest output and confirm it reports the missing `TOASTER_LAYOUT` export. If it reports a path alias or parser error, correct the test setup and rerun until the expected missing-export failure is observed.

### Task 2: Apply the shared upper-right layout

**Files:**
- Modify: `src/components/ui/sonner.tsx:1-40`
- Test: `src/components/ui/sonner.test.ts`

- [ ] **Step 1: Add the typed immutable layout defaults**

Immediately after the Sonner imports, add:

```ts
export const TOASTER_LAYOUT = {
  position: "top-right",
  offset: { top: 52, right: 12 },
  mobileOffset: { top: 52, right: 12, left: 12 },
} as const satisfies Pick<
  ToasterProps,
  "position" | "offset" | "mobileOffset"
>;
```

- [ ] **Step 2: Make the shared Toaster consume the defaults**

Replace the existing standalone `position="top-right"` prop with the shared configuration spread:

```tsx
<Sonner
  {...TOASTER_LAYOUT}
  theme={theme as ToasterProps["theme"]}
  className="toaster group"
  richColors
```

Leave the icon mapping, CSS custom properties, and final `{...props}` spread unchanged.

- [ ] **Step 3: Run the focused test and verify GREEN**

Run:

```powershell
pnpm.cmd test --run src/components/ui/sonner.test.ts
```

Expected: PASS, 1 test passed.

- [ ] **Step 4: Review the focused diff**

Run:

```powershell
git diff -- src/components/ui/sonner.tsx src/components/ui/sonner.test.ts
```

Expected: only the layout defaults, their use by `Sonner`, and the regression test are present. The existing user change to `position="top-right"` is incorporated rather than discarded.

- [ ] **Step 5: Commit the tested behavior**

```powershell
git add -- src/components/ui/sonner.tsx src/components/ui/sonner.test.ts
git commit -m "fix(ui): keep toast notifications visible"
```

Do not stage `Cargo.lock` or unrelated files.

### Task 3: Run complete frontend verification

**Files:**
- Verify: `src/components/ui/sonner.tsx`
- Verify: `src/components/ui/sonner.test.ts`

- [ ] **Step 1: Run the complete frontend test suite**

Run:

```powershell
pnpm.cmd test --run
```

Expected: PASS with the Toast regression test discovered and no failures.

- [ ] **Step 2: Run strict TypeScript checking and the production build**

Run:

```powershell
pnpm.cmd run build
```

Expected: exit code 0. Vite may retain the repository's existing large-chunk warning, but TypeScript must report no errors.

- [ ] **Step 3: Verify final repository state**

Run:

```powershell
git status --short --branch
git log -3 --oneline
```

Expected: the Toast implementation commit is present; the pre-existing `Cargo.lock` modification remains unstaged and unchanged; no temporary test artifacts exist.
