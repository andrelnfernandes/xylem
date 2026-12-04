// The home page (site/home.py): the demo's tabs and the Copy button. The
// page works without it: the tab buttons and Copy stay hidden, and the
// covers are links to the videos.
(function () {
  "use strict";
  // The page itself sets the "js" class in its <head>, before the first paint.

  // Tabs: only the active one plays its video; the others show their cover,
  // so the page loads one video, not four.
  var buttons = Array.prototype.slice.call(document.querySelectorAll('[role="tab"]'));
  var panels = buttons.map(function (b) { return document.getElementById(b.getAttribute("aria-controls")); });
  var covers = panels.map(function (p) { return p.querySelector("img").getAttribute("src"); });
  var loaded = false;

  function select(index, focus) {
    buttons.forEach(function (button, i) {
      var on = i === index;
      var img = panels[i].querySelector("img");
      button.setAttribute("aria-selected", on ? "true" : "false");
      button.tabIndex = on ? 0 : -1;
      panels[i].classList.toggle("active", on);
      var src = on && loaded ? panels[i].dataset.gif : covers[i];
      if (img.getAttribute("src") !== src) img.setAttribute("src", src);
    });
    if (focus) buttons[index].focus();
  }

  buttons.forEach(function (button, i) {
    button.hidden = false;
    button.addEventListener("click", function () { select(i, false); });
    button.addEventListener("keydown", function (event) {
      var step = event.key === "ArrowRight" ? 1 : event.key === "ArrowLeft" ? -1 : 0;
      if (!step) return;
      event.preventDefault();
      select((i + step + buttons.length) % buttons.length, true);
    });
  });
  if (buttons.length) {
    select(0, false);
    // The first video after the rest of the page.
    var start = function () { loaded = true; select(buttons.findIndex(function (b) { return b.getAttribute("aria-selected") === "true"; }), false); };
    if (document.readyState === "complete") start(); else window.addEventListener("load", start);
  }

  // Copy: only where the browser lets a page write to the clipboard.
  var copy = document.querySelector("button.copy");
  if (copy && navigator.clipboard) {
    var label = copy.textContent;
    copy.hidden = false;
    copy.addEventListener("click", function () {
      navigator.clipboard.writeText(copy.dataset.copy).then(function () {
        copy.textContent = copy.dataset.copied;
        setTimeout(function () { copy.textContent = label; }, 2000);
      });
    });
  }
})();
