import React, { useState } from "react";
import { motion, AnimatePresence } from "framer-motion";
import { Folder, X, FolderOpen } from "lucide-react";
import { useSync } from "../../context/SyncContext";

interface FolderPickerModalProps {
  isOpen: boolean;
  onClose: () => void;
}

export const FolderPickerModal: React.FC<FolderPickerModalProps> = ({ isOpen, onClose }) => {
  const { settings, updateSetting, addToast } = useSync();
  const [draft, setSelectedPath] = useState<string>();
  const selectedPath = draft ?? settings.destination_folder;

  if (!isOpen) return null;

  const handleSave = async () => {
    if (!selectedPath.trim()) {
      addToast("Invalid Path", "Please provide a valid folder path.", "warning");
      return;
    }
    if (await updateSetting("destination_folder", selectedPath.trim())) {
      setSelectedPath(undefined);
      onClose();
    }
  };

  return (
    <AnimatePresence>
      <div className="fixed inset-0 z-50 flex items-center justify-center p-4 sm:p-6 bg-black/80 backdrop-blur-sm select-none">
        {/* Backdrop */}
        <div className="absolute inset-0" onClick={onClose} />

        <motion.div
          initial={{ opacity: 0, scale: 0.95, y: 10 }}
          animate={{ opacity: 1, scale: 1, y: 0 }}
          exit={{ opacity: 0, scale: 0.95, y: 10 }}
          transition={{ duration: 0.2 }}
          className="relative z-10 w-full max-w-lg bg-[#121226]/95 border border-white/15 rounded-3xl p-6 sm:p-8 flex flex-col gap-6 shadow-2xl backdrop-blur-xl"
          onClick={(e) => e.stopPropagation()}
        >
          {/* Modal Header */}
          <div className="flex items-center justify-between">
            <div className="flex items-center gap-3">
              <div className="w-10 h-10 rounded-xl bg-purple-500/20 text-purple-400 flex items-center justify-center shadow-[0_0_15px_rgba(168,85,247,0.2)]">
                <FolderOpen size={20} />
              </div>
              <div className="flex flex-col">
                <h3 className="text-base font-semibold text-content-primary">
                  Choose Save Destination
                </h3>
                <span className="text-xs text-content-secondary">
                  Where backup files will be stored
                </span>
              </div>
            </div>

            <button
              onClick={onClose}
              className="w-8 h-8 rounded-full bg-white/5 hover:bg-white/10 text-content-secondary hover:text-white flex items-center justify-center transition-colors cursor-pointer"
            >
              <X size={16} />
            </button>
          </div>

          {/* Custom Path Input */}
          <div className="flex flex-col gap-2">
            <label className="text-xs font-medium text-content-secondary">
              Custom Directory Path
            </label>
            <div className="flex items-center gap-2 p-2 rounded-2xl bg-white/[0.04] border border-white/10 focus-within:border-purple-500/50 transition-all">
              <Folder size={18} className="text-purple-400 ml-2 shrink-0" />
              <input
                type="text"
                value={selectedPath}
                onChange={(e) => setSelectedPath(e.target.value)}
                placeholder="e.g. C:\Backups\SnapHarbor"
                className="bg-transparent border-none outline-none text-xs font-mono text-content-primary w-full px-2"
              />
            </div>
          </div>

          {/* Modal Actions */}
          <div className="flex items-center justify-end gap-3 pt-2 border-t border-white/5">
            <button
              onClick={onClose}
              className="px-5 py-2.5 rounded-xl text-xs font-medium text-content-secondary hover:text-content-primary bg-white/5 hover:bg-white/10 transition-colors cursor-pointer"
            >
              Cancel
            </button>
            <button
              onClick={handleSave}
              className="px-6 py-2.5 rounded-xl text-xs font-semibold text-white bg-purple-600 hover:bg-purple-500 shadow-[0_0_20px_rgba(168,85,247,0.3)] transition-all cursor-pointer"
            >
              Set Destination
            </button>
          </div>
        </motion.div>
      </div>
    </AnimatePresence>
  );
};
