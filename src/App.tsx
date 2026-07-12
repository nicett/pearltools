import { BrowserRouter, Routes, Route, Navigate } from "react-router-dom";
import { useEffect, useState } from "react";
import { Layout } from "@/components/Layout";
import { ErrorBoundary } from "@/components/ErrorBoundary";
import { Dashboard } from "@/pages/Dashboard";
import { WalletPage } from "@/pages/wallet/WalletPage";
import { SendPage } from "@/pages/wallet/SendPage";
import { HistoryPage } from "@/pages/wallet/HistoryPage";
import { ExchangePage } from "@/pages/exchange/ExchangePage";
import { MiningPage } from "@/pages/mining/MiningPage";
import { SettingsPage } from "@/pages/settings/SettingsPage";
import { SetupWizard } from "@/pages/setup/SetupWizard";
import { configLoad } from "@/api/system";
import { exchangeWsStart } from "@/api/exchange";
import { UpdateCheckerProvider } from "@/hooks/useUpdateChecker";

function AppInner() {
  const [needsSetup, setNeedsSetup] = useState<boolean | null>(null);

  useEffect(() => {
    configLoad()
      .then((cfg) => setNeedsSetup(!cfg.setup_completed))
      .catch(() => setNeedsSetup(true));
  }, []);

  // 全局启动交易所 WS 连接，切页不断开
  useEffect(() => {
    exchangeWsStart().catch(() => {});
  }, []);

  if (needsSetup === null) return <div className="p-4 text-muted">启动中…</div>;
  if (needsSetup)
    return (
      <BrowserRouter>
        <SetupWizard />
      </BrowserRouter>
    );

  return (
    <ErrorBoundary>
      <BrowserRouter>
        <Layout>
          <Routes>
            <Route path="/" element={<Navigate to="/dashboard" replace />} />
            <Route path="/dashboard" element={<Dashboard />} />
            <Route path="/wallet" element={<WalletPage />} />
            <Route path="/wallet/send" element={<SendPage />} />
            <Route path="/wallet/history" element={<HistoryPage />} />
            <Route path="/exchange" element={<ExchangePage />} />
            <Route
              path="/exchange/trade"
              element={<Navigate to="/exchange?tab=order" replace />}
            />
            <Route
              path="/exchange/withdraw"
              element={<Navigate to="/exchange?tab=withdraw" replace />}
            />
            <Route path="/mining" element={<MiningPage />} />
            <Route
              path="/mining/shares"
              element={<Navigate to="/mining?tab=shares" replace />}
            />
            <Route
              path="/mining/ledger"
              element={<Navigate to="/mining?tab=ledger" replace />}
            />
            <Route path="/settings" element={<SettingsPage />} />
            <Route path="/setup" element={<SetupWizard />} />
          </Routes>
        </Layout>
      </BrowserRouter>
    </ErrorBoundary>
  );
}

export default function App() {
  return (
    <UpdateCheckerProvider>
      <AppInner />
    </UpdateCheckerProvider>
  );
}
