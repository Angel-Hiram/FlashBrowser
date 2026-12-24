"use strict";
// Run before the stylesheet or any buttons are parsed. This keeps a saved
// dark theme dark on the first paint, including after a reload.
(() => {
  const saved = localStorage.getItem("theme");
  const system = matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light";
  document.documentElement.dataset.theme =
    saved === "light" || saved === "dark" ? saved : system;
})();
