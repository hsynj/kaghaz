export const RECENT_FILES_STORAGE_KEY = "kaghaz:recent-files";
export const MAX_RECENT_FILES = 8;

export interface RecentFileEntry {
  path: string;
  name: string;
  openedAt: number;
}

function extractFileName(filePath: string): string {
  const parts = filePath.split(/[\\/]/).filter(Boolean);
  return parts[parts.length - 1] || filePath;
}

export function getParentFolder(filePath: string): string {
  const normalized = filePath.replace(/\\/g, "/");
  const lastSlash = normalized.lastIndexOf("/");
  if (lastSlash <= 0) return "";
  return normalized.slice(0, lastSlash);
}

export function getRecentFiles(): RecentFileEntry[] {
  try {
    const raw = localStorage.getItem(RECENT_FILES_STORAGE_KEY);
    if (!raw) return [];
    const parsed = JSON.parse(raw);
    if (!Array.isArray(parsed)) return [];
    return parsed
      .filter(
        (item): item is RecentFileEntry =>
          typeof item === "object" &&
          item !== null &&
          typeof item.path === "string" &&
          item.path.trim().length > 0 &&
          typeof item.name === "string" &&
          typeof item.openedAt === "number",
      )
      .sort((a, b) => b.openedAt - a.openedAt)
      .slice(0, MAX_RECENT_FILES);
  } catch {
    return [];
  }
}

export function addRecentFile(
  filePath: string,
  fileName?: string,
): RecentFileEntry[] {
  const trimmedPath = filePath.trim();
  if (!trimmedPath) return getRecentFiles();

  const entry: RecentFileEntry = {
    path: trimmedPath,
    name: fileName?.trim() || extractFileName(trimmedPath),
    openedAt: Date.now(),
  };

  const existing = getRecentFiles().filter((item) => item.path !== trimmedPath);
  const next = [entry, ...existing].slice(0, MAX_RECENT_FILES);

  try {
    localStorage.setItem(RECENT_FILES_STORAGE_KEY, JSON.stringify(next));
  } catch {
    // Ignore storage quota or availability errors
  }

  return next;
}

export function clearRecentFiles(): RecentFileEntry[] {
  try {
    localStorage.removeItem(RECENT_FILES_STORAGE_KEY);
  } catch {
    // Ignore storage errors
  }
  return [];
}
