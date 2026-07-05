import { useCallback } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { configLoad, configSave, type AppConfig } from "@/api/system";

const KEY = ["system", "config"] as const;

export function useConfig() {
  const qc = useQueryClient();
  // ponytail: enabled:false — 调用方按需 load()，不自动触发
  const q = useQuery({ queryKey: KEY, queryFn: configLoad, enabled: false });

  const m = useMutation({
    mutationFn: (cfg: AppConfig) => configSave(cfg),
    onSuccess: (saved) => qc.setQueryData(KEY, saved),
  });

  const load = useCallback(async (): Promise<AppConfig | null> => {
    const res = await q.refetch();
    return res.data ?? null;
  }, [q]);

  const save = useCallback(async (cfg: AppConfig): Promise<boolean> => {
    try {
      await m.mutateAsync(cfg);
      return true;
    } catch {
      return false;
    }
  }, [m]);

  return {
    config: q.data ?? null,
    loading: m.isPending,
    error: q.error ? String(q.error) : m.error ? String(m.error) : null,
    load,
    save,
  };
}