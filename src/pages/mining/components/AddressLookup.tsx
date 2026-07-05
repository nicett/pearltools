import { useEffect, useState } from "react";
import { Input } from "@/components/ui/input";

interface Props {
  value: string;
  onChange: (address: string) => void;
  defaultAddress?: string;
  placeholder?: string;
}

export function AddressLookup({
  value,
  onChange,
  defaultAddress = "",
  placeholder = "输入矿工地址（prl1...）",
}: Props) {
  const [input, setInput] = useState(value || defaultAddress);

  useEffect(() => {
    if (value && value !== input) setInput(value);
  }, [value]);

  useEffect(() => {
    if (!value && defaultAddress && !input) {
      setInput(defaultAddress);
      onChange(defaultAddress);
    }
  }, [defaultAddress]);

  const handleSubmit = () => {
    const addr = input.trim();
    if (addr) onChange(addr);
  };

  return (
    <div className="flex items-center gap-2">
      <Input
        value={input}
        onChange={(e) => setInput(e.target.value)}
        onKeyDown={(e) => e.key === "Enter" && handleSubmit()}
        placeholder={placeholder}
        className="h-7 flex-1 font-mono text-xs"
      />
      <button
        onClick={handleSubmit}
        className="h-7 shrink-0 bg-primary px-3 text-xs text-primary-foreground hover:bg-primary/90"
      >
        查询
      </button>
      {defaultAddress && input !== defaultAddress && (
        <button
          onClick={() => {
            setInput(defaultAddress);
            onChange(defaultAddress);
          }}
          className="h-7 shrink-0 border border-border px-2 text-[10px] text-muted hover:bg-surface-dark"
          title="恢复默认监控地址"
        >
          默认
        </button>
      )}
    </div>
  );
}
