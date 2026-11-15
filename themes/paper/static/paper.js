// The switch between the light and the dark theme. The choice is kept by the browser, and without
// one the system decides.
// The menu of the header: on a narrow screen the links open from a button, and close with a click
// on one of them, outside, the Escape key or a wider screen. Without this script they stay in the
// header.
(function () {
  // The words of the interface in the language of the page, from the table that the site writes in it.
  var tr = (function () { var t = {}; try { t = JSON.parse(document.getElementById("dkt-strings").textContent) || {}; } catch (e) { /* English */ } return function (s) { return t[s] || s; }; })();
  var root = document.documentElement;
  var toggle = document.querySelector(".menu-toggle");
  var menu = document.getElementById("site-nav");
  if (!toggle || !menu) return;
  var narrow = matchMedia("(max-width: 600px)");
  function setMenu(open) {
    root.classList.toggle("menu-open", open);
    toggle.setAttribute("aria-expanded", String(open));
  }
  root.classList.add("menu-js");
  toggle.addEventListener("click", function () {
    setMenu(!root.classList.contains("menu-open"));
  });
  menu.addEventListener("click", function (e) {
    if (e.target.closest("a")) setMenu(false);
  });
  document.addEventListener("click", function (e) {
    if (root.classList.contains("menu-open") && !e.target.closest(".top")) setMenu(false);
  });
  document.addEventListener("keydown", function (e) {
    if (e.key === "Escape" && root.classList.contains("menu-open")) {
      setMenu(false);
      toggle.focus();
    }
  });
  narrow.addEventListener("change", function () {
    setMenu(false);
  });
})();

(function () {
  // The words of the interface in the language of the page, from the table that the site writes in it.
  var tr = (function () { var t = {}; try { t = JSON.parse(document.getElementById("dkt-strings").textContent) || {}; } catch (e) { /* English */ } return function (s) { return t[s] || s; }; })();
  var KEY = "theme";
  var root = document.documentElement;
  var query = matchMedia("(prefers-color-scheme: dark)");
  var button = document.querySelector(".theme-toggle");
  if (!button) return;
  function stored() {
    try {
      var t = localStorage.getItem(KEY);
      return t === "light" || t === "dark" ? t : null;
    } catch (e) {
      return null;
    }
  }
  function resolved() {
    return root.dataset.theme || (query.matches ? "dark" : "light");
  }
  function label() {
    var dark = resolved() === "dark";
    button.setAttribute("aria-label", dark ? tr("Switch to the light theme") : tr("Switch to the dark theme"));
    button.setAttribute("aria-pressed", String(dark));
  }
  label();
  button.addEventListener("click", function () {
    var next = resolved() === "dark" ? "light" : "dark";
    root.dataset.theme = next;
    try {
      localStorage.setItem(KEY, next);
    } catch (e) {}
    label();
  });
  query.addEventListener("change", function () {
    if (!stored()) label();
  });
})();
