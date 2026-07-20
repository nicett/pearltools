import { useState } from "react";
import { Button } from "@/components/ui/button";
import {
  Sheet,
  SheetContent,
  SheetHeader,
  SheetTitle,
  SheetDescription,
} from "@/components/ui/sheet";
import { OrdersTab } from "./OrdersTab";
import { DepositTab } from "./DepositTab";
import { WithdrawTab } from "./WithdrawTab";

interface Props {
  market: string;
}

type SheetType = "orders" | "deposit" | "withdraw" | null;

export function BottomTabs({ market }: Props) {
  const [openSheet, setOpenSheet] = useState<SheetType>(null);

  return (
    <>
      <div className="shrink-0 border-t border-border bg-surface">
        <div className="flex items-center justify-end gap-2 px-3 py-1.5">
          <Button
            size="sm"
            variant="outline"
            className="h-6 text-[10px]"
            onClick={() => setOpenSheet("deposit")}
          >
            充值记录
          </Button>
          <Button
            size="sm"
            variant="outline"
            className="h-6 text-[10px]"
            onClick={() => setOpenSheet("orders")}
          >
            订单
          </Button>
          <Button
            size="sm"
            variant="outline"
            className="h-6 text-[10px]"
            onClick={() => setOpenSheet("withdraw")}
          >
            提现
          </Button>
        </div>
      </div>

      {/* 订单 Sheet */}
      <Sheet open={openSheet === "orders"} onOpenChange={(o) => setOpenSheet(o ? "orders" : null)}>
        <SheetContent
          side="bottom"
          className="max-h-[80vh] overflow-y-auto"
          onPointerDownOutside={(e: Event) => e.preventDefault()}
        >
          <SheetHeader className="px-4 pt-4 pb-2">
            <SheetTitle className="text-sm">活跃订单</SheetTitle>
            <SheetDescription>
              当前市场的活跃订单列表
            </SheetDescription>
          </SheetHeader>
          <div className="px-4 pb-4">
            <OrdersTab market={market} />
          </div>
        </SheetContent>
      </Sheet>

      {/* 充值记录 Sheet */}
      <Sheet
        open={openSheet === "deposit"}
        onOpenChange={(open) => setOpenSheet(open ? "deposit" : null)}
      >
        <SheetContent
          side="bottom"
          className="max-h-[80vh] overflow-y-auto"
          onPointerDownOutside={(event: Event) => event.preventDefault()}
        >
          <SheetHeader className="px-4 pt-4 pb-2">
            <SheetTitle className="text-sm">充值记录</SheetTitle>
            <SheetDescription>
              SafeTrade 已检测到的充值及其入账状态
            </SheetDescription>
          </SheetHeader>
          <div className="px-4 pb-4">
            <DepositTab />
          </div>
        </SheetContent>
      </Sheet>

      {/* 提现 Sheet */}
      <Sheet open={openSheet === "withdraw"} onOpenChange={(o) => setOpenSheet(o ? "withdraw" : null)}>
        <SheetContent
          side="bottom"
          className="max-h-[80vh] overflow-y-auto"
          onPointerDownOutside={(e: Event) => e.preventDefault()}
        >
          <SheetHeader className="px-4 pt-4 pb-2">
            <SheetTitle className="text-sm">提现</SheetTitle>
            <SheetDescription>
              从 SafeTrade 账户提币到白名单地址
            </SheetDescription>
          </SheetHeader>
          <div className="px-4 pb-4">
            <WithdrawTab />
          </div>
        </SheetContent>
      </Sheet>
    </>
  );
}
