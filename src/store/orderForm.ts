import { create } from "zustand";

/**
 * 全局下单表单状态：盘口点击价格时通过 `setPrice` 写入，OrderForm 监听以预填价格。
 * 仅维护 `selectedPrice` 单字段，避免不必要的全局耦合。
 */
interface OrderFormState {
  selectedPrice: string | null;
  setPrice: (price: string | null) => void;
}

export const useOrderFormStore = create<OrderFormState>((set) => ({
  selectedPrice: null,
  setPrice: (price) => set({ selectedPrice: price }),
}));
