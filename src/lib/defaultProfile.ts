import { dashboardState } from "../store.svelte";

/** The profile meant when none is named; the backend decides which one that is. */
export const defaultProfile = (): string => dashboardState?.systemInfo?.default_profile || "default";

/** True when the app runs on the krun stack instead of the user's own Colima. */
export const onKrunStack = (): boolean => defaultProfile() === "krun";
