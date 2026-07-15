# Atomic Coin Switching Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Make PRL/MDL switching commit only after backend confirmation, keep wallet cache aligned with the confirmed coin, prevent duplicate requests, and report accurate success or failure through the existing shadcn/ui Sonner integration.

**Architecture:** Keep orchestration inside the small `CoinSwitcher` component because it owns the user action, store transition, and wallet query boundary. Use a synchronous ref as the single-flight guard, preserve the current `activeCoin` while the Tauri command is pending, and publish the target coin only after clearing unscoped wallet cache entries. Component tests run in jsdom with the real Zustand store and React Query client while mocking only the Tauri wrapper and Sonner.

**Tech Stack:** React 19, TypeScript 6, Zustand 5, TanStack React Query 5, Sonner 2 through shadcn/ui, Vitest 4, jsdom, pnpm.

---

## File Map

- Modify `package.json`: add jsdom as the Vitest browser-environment dependency.
- Modify `pnpm-lock.yaml`: lock the jsdom dependency graph.
- Create `src/components/CoinSwitcher.test.tsx`: cover pending, success, failure, no-op, cache, Toast, and duplicate-click behavior.
- Modify `src/components/CoinSwitcher.tsx`: implement backend-confirmed switching, cache coordination, normalized Toast feedback, and the synchronous in-flight guard.

No Rust files, global Toast configuration, store shape, or query-key schema change in this subproject.

### Task 1: Backend-confirmed success path

**Files:**
- Modify: `package.json`
- Modify: `pnpm-lock.yaml`
- Create: `src/components/CoinSwitcher.test.tsx`
- Modify: `src/components/CoinSwitcher.tsx:1-30`

- [ ] **Step 1: Install the jsdom test environment**

Run:

```powershell
pnpm.cmd add -D jsdom
```

Expected: `package.json` gains `jsdom` under `devDependencies`, `pnpm-lock.yaml` changes, and the command exits 0.

- [ ] **Step 2: Write the failing pending/success test**

Create `src/components/CoinSwitcher.test.tsx`:

```tsx
// @vitest-environment jsdom

import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { CoinSwitcher } from "@/components/CoinSwitcher";
import { useCoinStore } from "@/store/coin";

const mocks = vi.hoisted(() => ({
  coinSwitch: vi.fn(),
  toastSuccess: vi.fn(),
}));

vi.mock("@/api/wallet", () => ({ coinSwitch: mocks.coinSwitch }));
vi.mock("sonner", () => ({
  toast: { success: mocks.toastSuccess, error: vi.fn() },
}));

function deferred<T>() {
  let resolve!: (value: T) => void;
  const promise = new Promise<T>((done) => {
    resolve = done;
  });
  return { promise, resolve };
}

describe("CoinSwitcher", () => {
  let container: HTMLDivElement;
  let root: Root | undefined;

  beforeEach(() => {
    mocks.coinSwitch.mockReset();
    mocks.toastSuccess.mockReset();
    useCoinStore.setState({ activeCoin: "prl", isSwitching: false });
    container = document.createElement("div");
    document.body.appendChild(container);
  });

  afterEach(() => {
    act(() => root?.unmount());
    container.remove();
  });

  function renderSwitcher(queryClient: QueryClient) {
    act(() => {
      root = createRoot(container);
      root.render(
        <QueryClientProvider client={queryClient}>
          <CoinSwitcher />
        </QueryClientProvider>,
      );
    });
  }

  function button(coin: "prl" | "mdl") {
    const match = Array.from(container.querySelectorAll("button")).find(
      (item) => item.textContent === coin,
    );
    if (!match) throw new Error(`Missing ${coin} button`);
    return match;
  }

  it("keeps the current coin until the backend confirms, then refreshes wallet data", async () => {
    const pending = deferred<string>();
    mocks.coinSwitch.mockReturnValueOnce(pending.promise);
    const queryClient = new QueryClient();
    const cancel = vi.spyOn(queryClient, "cancelQueries").mockResolvedValue();
    const remove = vi.spyOn(queryClient, "removeQueries").mockImplementation(() => {
      expect(useCoinStore.getState().activeCoin).toBe("prl");
    });
    const invalidate = vi
      .spyOn(queryClient, "invalidateQueries")
      .mockResolvedValue();
    renderSwitcher(queryClient);

    act(() => button("mdl").click());

    expect(useCoinStore.getState()).toMatchObject({
      activeCoin: "prl",
      isSwitching: true,
    });
    expect(cancel).toHaveBeenCalledWith({ queryKey: ["wallet"] });

    pending.resolve("mdl");
    await act(async () => {
      await pending.promise;
      await Promise.resolve();
    });

    expect(mocks.coinSwitch).toHaveBeenCalledWith({ coin: "mdl" });
    expect(remove).toHaveBeenCalledWith({ queryKey: ["wallet"] });
    expect(invalidate).toHaveBeenCalledWith({ queryKey: ["wallet"] });
    expect(useCoinStore.getState()).toMatchObject({
      activeCoin: "mdl",
      isSwitching: false,
    });
    expect(mocks.toastSuccess).toHaveBeenCalledWith("已切换至 MDL");
  });
});
```

- [ ] **Step 3: Run the focused test and verify it fails for the optimistic update**

Run:

```powershell
pnpm.cmd test -- --run src/components/CoinSwitcher.test.tsx
```

Expected: FAIL because `activeCoin` is already `mdl` while `coinSwitch` is still pending; the current component also has no success Toast.

- [ ] **Step 4: Implement the minimal confirmed success path**

In `src/components/CoinSwitcher.tsx`, add the Sonner import:

```tsx
import { toast } from "sonner";
```

Replace `switchTo` with:

```tsx
const switchTo = async (coin: "prl" | "mdl") => {
  if (coin === activeCoin || isSwitching) return;
  setSwitching(true);
  try {
    await qc.cancelQueries({ queryKey: ["wallet"] });
    await coinSwitch({ coin });
    qc.removeQueries({ queryKey: ["wallet"] });
    setActiveCoin(coin);
    void qc.invalidateQueries({ queryKey: ["wallet"] }).catch(() => {});
    toast.success(`已切换至 ${coin.toUpperCase()}`);
  } finally {
    setSwitching(false);
  }
};
```

- [ ] **Step 5: Run the focused test and verify it passes**

Run:

```powershell
pnpm.cmd test -- --run src/components/CoinSwitcher.test.tsx
```

Expected: PASS, 1 test passed.

- [ ] **Step 6: Commit the confirmed success path**

```powershell
git add package.json pnpm-lock.yaml src/components/CoinSwitcher.tsx src/components/CoinSwitcher.test.tsx
git commit -m "fix(ui): confirm coin switch before updating state"
```

### Task 2: Failure recovery and normalized error Toast

**Files:**
- Modify: `src/components/CoinSwitcher.test.tsx`
- Modify: `src/components/CoinSwitcher.tsx:1-35`

- [ ] **Step 1: Expose the mocked error Toast and reset it between tests**

Change the hoisted mock in `src/components/CoinSwitcher.test.tsx` to:

```tsx
const mocks = vi.hoisted(() => ({
  coinSwitch: vi.fn(),
  toastSuccess: vi.fn(),
  toastError: vi.fn(),
}));

vi.mock("@/api/wallet", () => ({ coinSwitch: mocks.coinSwitch }));
vi.mock("sonner", () => ({
  toast: { success: mocks.toastSuccess, error: mocks.toastError },
}));
```

Add this reset beside the other resets in `beforeEach`:

```tsx
mocks.toastError.mockReset();
```

- [ ] **Step 2: Write the failing rejection test**

Append inside the existing `describe` block:

```tsx
it("preserves the current coin and resumes wallet queries when switching fails", async () => {
  mocks.coinSwitch.mockRejectedValueOnce({
    data: { message: "节点不可用" },
  });
  const queryClient = new QueryClient();
  const remove = vi.spyOn(queryClient, "removeQueries");
  const invalidate = vi
    .spyOn(queryClient, "invalidateQueries")
    .mockResolvedValue();
  renderSwitcher(queryClient);

  act(() => button("mdl").click());
  await act(async () => {
    await Promise.resolve();
    await Promise.resolve();
  });

  expect(useCoinStore.getState()).toMatchObject({
    activeCoin: "prl",
    isSwitching: false,
  });
  expect(remove).not.toHaveBeenCalled();
  expect(invalidate).toHaveBeenCalledWith({ queryKey: ["wallet"] });
  expect(mocks.toastSuccess).not.toHaveBeenCalled();
  expect(mocks.toastError).toHaveBeenCalledWith("币种切换失败", {
    description: "节点不可用",
  });
});
```

- [ ] **Step 3: Run the focused test and verify failure feedback is missing**

Run:

```powershell
pnpm.cmd test -- --run src/components/CoinSwitcher.test.tsx
```

Expected: FAIL because the rejected click handler does not call `toast.error` or invalidate the current coin's cancelled wallet queries.

- [ ] **Step 4: Implement failure recovery**

Change the utility import in `src/components/CoinSwitcher.tsx`:

```tsx
import { cn, errMsg } from "@/lib/utils";
```

Insert this `catch` between the existing `try` body and `finally`:

```tsx
} catch (error) {
  void qc.invalidateQueries({ queryKey: ["wallet"] }).catch(() => {});
  toast.error("币种切换失败", { description: errMsg(error) });
} finally {
```

This catch covers both wallet-query cancellation failure and Tauri command failure. It never removes cache or changes `activeCoin`.

- [ ] **Step 5: Run the focused test and complete frontend tests**

Run:

```powershell
pnpm.cmd test -- --run src/components/CoinSwitcher.test.tsx
pnpm.cmd test -- --run
```

Expected: focused test reports 2 passed; complete suite reports 2 files and 4 tests passed.

- [ ] **Step 6: Commit failure recovery**

```powershell
git add src/components/CoinSwitcher.tsx src/components/CoinSwitcher.test.tsx
git commit -m "fix(ui): report coin switch failures"
```

### Task 3: Synchronous duplicate-request guard and no-op behavior

**Files:**
- Modify: `src/components/CoinSwitcher.test.tsx`
- Modify: `src/components/CoinSwitcher.tsx:1-40`

- [ ] **Step 1: Write the failing rapid-click and current-coin tests**

Append inside the existing `describe` block:

```tsx
it("issues only one command for rapid repeated clicks", async () => {
  const pending = deferred<string>();
  mocks.coinSwitch.mockReturnValue(pending.promise);
  const queryClient = new QueryClient();
  vi.spyOn(queryClient, "invalidateQueries").mockResolvedValue();
  renderSwitcher(queryClient);

  await act(async () => {
    button("mdl").click();
    button("mdl").click();
    await Promise.resolve();
  });

  expect(mocks.coinSwitch).toHaveBeenCalledTimes(1);

  pending.resolve("mdl");
  await act(async () => {
    await pending.promise;
    await Promise.resolve();
  });
});

it("does nothing when the selected coin is clicked", () => {
  const queryClient = new QueryClient();
  const cancel = vi.spyOn(queryClient, "cancelQueries");
  renderSwitcher(queryClient);

  act(() => button("prl").click());

  expect(cancel).not.toHaveBeenCalled();
  expect(mocks.coinSwitch).not.toHaveBeenCalled();
  expect(mocks.toastSuccess).not.toHaveBeenCalled();
  expect(mocks.toastError).not.toHaveBeenCalled();
  expect(useCoinStore.getState()).toMatchObject({
    activeCoin: "prl",
    isSwitching: false,
  });
});
```

- [ ] **Step 2: Run the focused test and verify duplicate requests are possible**

Run:

```powershell
pnpm.cmd test -- --run src/components/CoinSwitcher.test.tsx
```

Expected: FAIL because two clicks in the same React batch can both observe the render-time `isSwitching === false` value and invoke the backend twice.

- [ ] **Step 3: Add the synchronous single-flight ref**

Add the React import in `src/components/CoinSwitcher.tsx`:

```tsx
import { useRef } from "react";
```

After `const qc = useQueryClient();`, add:

```tsx
const switchingRef = useRef(false);
```

Change the beginning of `switchTo` to:

```tsx
const switchTo = async (coin: "prl" | "mdl") => {
  if (coin === activeCoin || isSwitching || switchingRef.current) return;
  switchingRef.current = true;
  setSwitching(true);
```

Change the existing `finally` block to release both locks:

```tsx
} finally {
  switchingRef.current = false;
  setSwitching(false);
}
```

- [ ] **Step 4: Run the focused and complete test suites**

Run:

```powershell
pnpm.cmd test -- --run src/components/CoinSwitcher.test.tsx
pnpm.cmd test -- --run
```

Expected: focused test reports 4 passed; complete suite reports 2 files and 6 tests passed.

- [ ] **Step 5: Commit the concurrency guard**

```powershell
git add src/components/CoinSwitcher.tsx src/components/CoinSwitcher.test.tsx
git commit -m "fix(ui): prevent concurrent coin switches"
```

### Task 4: Final verification

**Files:**
- Verify only; no planned source changes.

- [ ] **Step 1: Check formatting and unintended changes**

Run:

```powershell
git diff --check
git status --short
```

Expected: `git diff --check` emits no errors. Status contains no uncommitted source changes; ignored build outputs and dependency directories do not appear.

- [ ] **Step 2: Run the complete frontend suite**

Run:

```powershell
pnpm.cmd test -- --run
```

Expected: PASS, 2 test files and 6 tests passed.

- [ ] **Step 3: Run the production frontend build**

Run:

```powershell
pnpm.cmd run build
```

Expected: TypeScript and Vite exit 0. The existing large-chunk advisory may remain, but there are no errors.

- [ ] **Step 4: Review the final diff against the approved design**

Run:

```powershell
git diff master...HEAD -- package.json pnpm-lock.yaml src/components/CoinSwitcher.tsx src/components/CoinSwitcher.test.tsx
```

Expected: the diff is limited to the jsdom test dependency, the focused component tests, and the approved atomic switching behavior. No Rust, store-schema, global Toast, or unrelated page changes appear.
