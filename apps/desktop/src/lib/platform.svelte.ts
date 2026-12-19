// The system Raya runs on, as the app reports it. Windows shows WSL and Windows projects;
// Linux has only projects on its own disk.
export const platform = $state<{ os: "windows" | "linux" | "macos" }>({ os: "windows" });

export const isWindows = () => platform.os === "windows";
