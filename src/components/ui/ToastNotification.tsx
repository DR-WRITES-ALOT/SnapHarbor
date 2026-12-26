import React from "react";
import { motion, AnimatePresence } from "framer-motion";
import { CheckCircle2, Info, AlertTriangle, XCircle, X } from "lucide-react";
import { useSync } from "../../context/SyncContext";

export const ToastNotification: React.FC = () => {
  const { toasts, dismissToast } = useSync();

  const getIcon = (type: string) => {
    switch (type) {
      case "success":
        return <CheckCircle2 size={18} className="shrink-0" />;
      case "warning":
        return <AlertTriangle size={18} className="shrink-0" />;
      case "error":
        return <XCircle size={18} className="shrink-0" />;
      default:
        return <Info size={18} className="shrink-0" />;
    }
  };

  return (
    <div aria-live="polite" className="fixed bottom-6 right-6 z-50 flex flex-col gap-3 max-w-sm w-full pointer-events-none">
      <AnimatePresence>
        {toasts.map((toast) => (
          <motion.div
            key={toast.id}
            initial={{ opacity: 0, y: 20, scale: 0.95 }}
            animate={{ opacity: 1, y: 0, scale: 1 }}
            exit={{ opacity: 0, y: -10, scale: 0.95 }}
            transition={{ duration: 0.2 }}
            data-tone={toast.type}
            className="toast-notice pointer-events-auto p-4 rounded-2xl border shadow-2xl flex items-start gap-3 text-xs"
          >
            <div className="mt-0.5">{getIcon(toast.type)}</div>
            <div className="flex-1 flex flex-col gap-0.5">
              <span className="font-semibold text-content-primary">{toast.title}</span>
              <span className="text-content-secondary break-words leading-relaxed">
                {toast.description}
              </span>
            </div>
            <button
              onClick={() => dismissToast(toast.id)}
              className="text-content-secondary hover:text-content-primary transition-colors cursor-pointer p-0.5"
            >
              <X size={14} />
            </button>
          </motion.div>
        ))}
      </AnimatePresence>
    </div>
  );
};
