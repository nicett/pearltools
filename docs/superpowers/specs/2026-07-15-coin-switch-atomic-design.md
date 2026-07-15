# Atomic Coin Switching Design

## Context

PearlTools shares the selected PRL/MDL coin through `useCoinStore`. Wallet,
exchange, mining, dashboard, amount formatting, and the global synchronization
hook all derive behavior from `activeCoin`.

The current `CoinSwitcher` changes `activeCoin` before the Tauri `coin_switch`
command succeeds. If the command rejects, the frontend remains on the requested
coin while the Rust wallet state may still use the previous coin. The component
also has no failure Toast or rollback path. Because wallet React Query keys are
shared between coins rather than including the coin symbol, cache replacement must
be coordinated with the state transition.

## Goal

Make coin switching an atomic user-visible operation: the application commits the
new active coin only after the backend confirms the switch, never displays stale
wallet data as belonging to the new coin, and gives accurate success or failure
feedback.

## Considered Approaches

### Optimistic update with rollback

Immediately highlight the target coin and restore the old coin if the backend call
fails. This feels slightly faster, but every consumer of `activeCoin` can briefly
request or render data for a backend state that has not switched yet. Rollback also
has to repair queries started during that interval.

### Backend-confirmed atomic switch (selected)

Keep the current coin selected and place coin-dependent pages in their existing
switching state until the backend succeeds. Then clear old wallet cache entries and
commit the new coin. This avoids cross-layer disagreement and makes failure handling
simple and deterministic.

### Query backend state after every attempt

Add a separate backend command to read and reconcile the active coin after each
switch. This would be useful if switching could partially succeed, but the current
Rust `WalletState::switch_coin` constructs the new data source before updating its
state. A new command and reconciliation protocol are unnecessary for this bug.

## Design

`CoinSwitcher.switchTo` will implement one guarded asynchronous transaction:

1. Ignore requests for the already-active coin and requests received while another
   switch is in flight.
2. Set `isSwitching` so all switch buttons are disabled and existing page-level
   switching overlays remain active. Keep `activeCoin` unchanged.
3. Await cancellation of active wallet queries before asking the backend to switch.
4. Invoke `coin_switch` with the requested coin.
5. On success, remove wallet queries holding data for the previous backend coin,
   update `activeCoin`, and invalidate the wallet query family so mounted consumers
   fetch data for the confirmed coin.
6. Show a success Toast identifying the confirmed PRL or MDL coin.
7. On failure, leave `activeCoin` and its existing cached data unchanged, invalidate
   the wallet query family so any request cancelled in step 3 resumes for the current
   coin, and show an error Toast whose description is produced by the shared `errMsg`
   normalizer.
8. Always release the switching lock in `finally`.

The in-flight guard must not depend only on the next React render. A component-local
ref will be set synchronously at entry and cleared in `finally`, preventing a fast
double click from issuing two backend commands before `isSwitching` rerenders the
buttons.

The success path must clear the old wallet cache before publishing the new
`activeCoin`. This ordering prevents observers from briefly presenting the previous
coin's unscoped cached balances, addresses, transactions, fee, or UTXOs under the
new symbol. Exchange queries already include market-specific keys and derive their
market from `activeCoin`; they do not require blanket removal here.

## Toast Behavior

- Success: `toast.success` with a concise message such as `已切换至 MDL`.
- Failure: `toast.error("币种切换失败", { description: errMsg(error) })`.
- Ignored clicks for the current coin or during an existing switch do not produce a
  Toast because no new operation was attempted.

Toast publication continues through the project's shadcn/ui Sonner integration;
no new notification implementation or per-call position override is introduced.

## Scope

In scope:

- Correct `CoinSwitcher` state ordering and failure handling.
- Prevent concurrent duplicate switch requests.
- Coordinate the wallet query cache with a confirmed switch.
- Add success and error Toast feedback.
- Add focused frontend regression tests.

Out of scope:

- Adding coin symbols to every React Query key.
- Changing the Rust coin-switching command or wallet state implementation.
- Changing global Toast placement or styling.
- Fixing credential saving, update checks, error misclassification, or other missing
  feedback; those are separate prioritized subprojects.

## Testing Strategy

Add component-level tests around `CoinSwitcher` with mocked coin state, Tauri API,
query client, and Sonner calls. Tests will first demonstrate the current failure and
then verify:

1. `activeCoin` does not change while `coin_switch` is pending.
2. A successful command clears/refetches wallet data, commits the requested coin,
   shows one success Toast, and releases the lock.
3. A rejected command preserves the old coin and available cache, resumes current-coin
   wallet queries, shows the normalized error Toast, and releases the lock.
4. Rapid repeated clicks issue only one backend command.
5. Clicking the already-active coin issues no command and no Toast.

Run the focused test first, followed by the complete frontend test suite and
production build.

## Acceptance Criteria

1. The selected coin changes only after backend confirmation.
2. A failed switch leaves frontend and backend on the original coin.
3. Old wallet cache data is never presented under the newly selected coin.
4. Only one coin-switch command can be active at a time.
5. Successful and failed attempts produce accurate shadcn/ui Sonner Toast feedback.
6. Existing page switching overlays and disabled states continue to work.
7. Focused tests, the complete frontend test suite, and the production build pass.
