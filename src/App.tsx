import { BrowserRouter, Routes, Route, Navigate } from "react-router-dom";
import { lazy, Suspense, useEffect, useState } from "react";
import { Layout } from "@/components/Layout";
import { ErrorBoundary } from "@/components/ErrorBoundary";
import { configLoad } from "@/api/system";
import { exchangeWsStart } from "@/api/exchange";
import { UpdateCheckerProvider } from "@/hooks/useUpdateChecker";

const Dashboard = lazy(() =>
  import("@/pages/Dashboard").then((module) => ({ default: module.Dashboard })),
);
const WalletPage = lazy(() =>
  import("@/pages/wallet/WalletPage").then((module) => ({ default: module.WalletPage })),
);
const SendPage = lazy(() =>
  import("@/pages/wallet/SendPage").then((module) => ({ default: module.SendPage })),
);
const HistoryPage = lazy(() =>
  import("@/pages/wallet/HistoryPage").then((module) => ({ default: module.HistoryPage })),
);
const ExchangePage = lazy(() =>
  import("@/pages/exchange/ExchangePage").then((module) => ({ default: module.ExchangePage })),
);
const MiningPage = lazy(() =>
  import("@/pages/mining/MiningPage").then((module) => ({ default: module.MiningPage })),
);
const SettingsPage = lazy(() =>
  import("@/pages/settings/SettingsPage").then((module) => ({ default: module.SettingsPage })),
);
const AutomationPage = lazy(() =>
  import("@/pages/automation/AutomationPage").then((module) => ({
    default: module.AutomationPage,
  })),
);
const SetupWizard = lazy(() =>
  import("@/pages/setup/SetupWizard").then((module) => ({ default: module.SetupWizard })),
);

function PageFallback() {
  return <div className="p-4 text-xs text-muted">页面加载中…</div>;
}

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
        <Suspense fallback={<PageFallback />}>
          <SetupWizard />
        </Suspense>
      </BrowserRouter>
    );

  return (
    <ErrorBoundary>
      <BrowserRouter>
        <Layout>
          <Suspense fallback={<PageFallback />}>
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
              <Route path="/automation" element={<AutomationPage />} />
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
          </Suspense>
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
