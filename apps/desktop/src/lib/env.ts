/** True in the browser preview (`npm run dev` opened in a browser), false inside the app. */
export const isPreview = !("__TAURI_INTERNALS__" in window);
